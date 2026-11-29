use crate::clubs::club::{Club, ClubCreation, ClubPublic};
use heed::byteorder::BigEndian;
use heed::types::U64;
use heed::{CommitOrAbort, Database, Env, EnvOpenOptions};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ClubsDB {
    pub(crate) env: Env,
    pub(crate) db: Database<'static, U64<BigEndian>, Club>,
}

fn get_db_dir() -> PathBuf {
    let home_dir = home::home_dir().expect("could not find home directory =[");
    home_dir.join(".clubs/clubs/database/clubsdb")
}

impl ClubsDB {
    pub fn new() -> anyhow::Result<Self> {
        let path = get_db_dir();
        fs::create_dir_all(&path)?;

        let env = unsafe {
            EnvOpenOptions::new()
                .map_size(10 * 1024 * 1024 * 1024)
                .max_dbs(2)
                .open(path)?
        };

        let wtxn = env.write_txn()?;
        let db = env
            .create_databases_and_commit(wtxn, |wdo, wtxn| {
                wdo.database_options()
                    .types::<U64<BigEndian>, Club>()
                    .name("clubs")
                    .create(wtxn)
                    .map(CommitOrAbort::<_, ()>::Commit)
            })?
            .unwrap_commit();

        Ok(Self { env, db })
    }

    pub fn create_club(&self, club_creation: ClubCreation) -> heed::Result<u64> {
        let mut wtxn = self.env.write_txn()?;

        let id = self.db.last(&wtxn)?.map_or(1, |(last_id, _)| last_id + 1);

        let club = club_creation.into_club(id);
        self.db.put(&mut wtxn, &id, &club)?;

        wtxn.commit()?;
        Ok(id)
    }

    pub fn find_club(&self, id: u64) -> heed::Result<Option<Club>> {
        let rtxn = self.env.read_txn()?;
        self.db.get(&rtxn, &id)
    }

    pub fn pending_clubs(&self) -> heed::Result<Vec<Club>> {
        let rtxn = self.env.read_txn()?;
        let mut clubs = Vec::new();
        for entry in self.db.iter(&rtxn)? {
            let club = entry?.1;
            if !club.is_approved && !club.is_rejected {
                clubs.push(club);
            }
        }
        clubs.sort_by_key(|club| club.created);
        Ok(clubs)
    }

    pub fn public_clubs(&self) -> heed::Result<Vec<ClubPublic>> {
        let rtxn = self.env.read_txn()?;
        let mut clubs = Vec::new();
        for entry in self.db.iter(&rtxn)? {
            let club = entry?.1;
            if club.is_approved && !club.is_rejected {
                clubs.push(ClubPublic {
                    id: club.id,
                    created: club.created,
                    name: club.name,
                    about: club.about,
                    owner_id: club.owner_id,
                    member_ids: club.member_ids,
                });
            }
        }
        clubs.sort_by_key(|club| club.created);
        Ok(clubs)
    }

    pub fn approve_club(&self, id: u64, approved_by: u64) -> heed::Result<Option<Club>> {
        let mut wtxn = self.env.write_txn()?;
        let Some(mut club) = self.db.get(&wtxn, &id)? else {
            return Ok(None);
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        club.is_approved = true;
        club.approved_at = Some(now);
        club.approved_by = Some(approved_by);
        club.member_ids.extend(club.owner_id.iter().copied());
        self.db.put(&mut wtxn, &id, &club)?;
        wtxn.commit()?;
        Ok(Some(club))
    }

    pub fn reject_club(&self, id: u64, rejected_by: u64) -> heed::Result<Option<Club>> {
        let mut wtxn = self.env.write_txn()?;
        let Some(mut club) = self.db.get(&wtxn, &id)? else {
            return Ok(None);
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        club.is_rejected = true;
        club.rejected_at = Some(now);
        club.rejected_by = Some(rejected_by);
        self.db.put(&mut wtxn, &id, &club)?;
        wtxn.commit()?;
        Ok(Some(club))
    }
}
