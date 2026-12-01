use crate::accounting::account::{Account, AccountCreation};
use crate::accounting::jwt::Role;
use heed::byteorder::BigEndian;
use heed::types::U64;
use heed::{CommitOrAbort, Database, Env, EnvOpenOptions, PutFlags};
use std::fs;
use std::path::PathBuf;

pub struct AccountsDB {
    pub(crate) env: Env,
    pub(crate) db: Database<'static, U64<BigEndian>, Account>,
}

fn get_db_dir() -> PathBuf {
    let home_dir = home::home_dir().expect("could not find home directory =[");
    home_dir.join(".clubs/accounting/database/accountsdb")
}

impl AccountsDB {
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
                    .types::<U64<BigEndian>, Account>()
                    .name("accounts")
                    .create(wtxn)
                    .map(CommitOrAbort::<_, ()>::Commit)
            })?
            .unwrap_commit();

        Ok(Self { env, db })
    }

    pub fn create_account(&self, account: AccountCreation) -> heed::Result<u64> {
        let mut wtxn = self.env.write_txn()?;

        let id = self.db.last(&wtxn)?.map_or(1, |(last_id, _)| last_id + 1);
        let account = account.into_account(id);

        self.db
            .put_with_flags(&mut wtxn, PutFlags::NO_OVERWRITE, &id, &account)?;

        wtxn.commit()?;
        Ok(id)
    }

    pub fn add_owned_club(&self, user_id: u64, club_id: u64) -> heed::Result<bool> {
        let mut wtxn = self.env.write_txn()?;
        let Some(mut account) = self.db.get(&wtxn, &user_id)? else {
            return Ok(false);
        };
        account.owned_clubs_ids.insert(club_id);
        self.db.put(&mut wtxn, &user_id, &account)?;
        wtxn.commit()?;
        Ok(true)
    }

    pub fn add_joined_club(&self, user_id: u64, club_id: u64) -> heed::Result<bool> {
        let mut wtxn = self.env.write_txn()?;
        let Some(mut account) = self.db.get(&wtxn, &user_id)? else {
            return Ok(false);
        };
        account.joined_clubs_ids.insert(club_id);
        self.db.put(&mut wtxn, &user_id, &account)?;
        wtxn.commit()?;
        Ok(true)
    }

    pub fn remove_joined_club(&self, user_id: u64, club_id: u64) -> heed::Result<bool> {
        let mut wtxn = self.env.write_txn()?;
        let Some(mut account) = self.db.get(&wtxn, &user_id)? else {
            return Ok(false);
        };
        account.joined_clubs_ids.remove(&club_id);
        self.db.put(&mut wtxn, &user_id, &account)?;
        wtxn.commit()?;
        Ok(true)
    }

    pub fn remove_owned_club(&self, user_id: u64, club_id: u64) -> heed::Result<bool> {
        let mut wtxn = self.env.write_txn()?;
        let Some(mut account) = self.db.get(&wtxn, &user_id)? else {
            return Ok(false);
        };
        account.owned_clubs_ids.remove(&club_id);
        self.db.put(&mut wtxn, &user_id, &account)?;
        wtxn.commit()?;
        Ok(true)
    }

    pub fn find_account(&self, id: u64) -> heed::Result<Option<Account>> {
        let rtxn = self.env.read_txn()?;
        self.db.get(&rtxn, &id)
    }

    pub fn set_role(&self, user_id: u64, role: Role) -> heed::Result<bool> {
        let mut wtxn = self.env.write_txn()?;
        let Some(mut account) = self.db.get(&wtxn, &user_id)? else {
            return Ok(false);
        };
        account.role = role;
        account.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.db.put(&mut wtxn, &user_id, &account)?;
        wtxn.commit()?;
        Ok(true)
    }
}
