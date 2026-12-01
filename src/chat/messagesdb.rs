use heed::byteorder::BigEndian;
use heed::types::U64;
use heed::{BytesDecode, BytesEncode, CommitOrAbort, Database, Env, EnvOpenOptions};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatKind {
    Global,
    Club,
    Announcement,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRecord {
    pub id: u64,
    pub club_id: Option<u64>,
    pub kind: ChatKind,
    pub title: Option<String>,
    pub message: String,
    pub sent: u64,
    pub user_id: u64,
    pub username: String,
}

#[derive(Debug, Clone)]
pub struct ChatRecordCreation {
    pub club_id: Option<u64>,
    pub kind: ChatKind,
    pub title: Option<String>,
    pub message: String,
    pub user_id: u64,
    pub username: String,
}

pub struct MessagesDB {
    pub(crate) env: Env,
    pub(crate) db: Database<'static, U64<BigEndian>, ChatRecord>,
}

fn get_db_dir() -> PathBuf {
    let home_dir = home::home_dir().expect("could not find home directory =[");
    home_dir.join(".clubs/chat/database/messagesdb")
}

impl MessagesDB {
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
                    .types::<U64<BigEndian>, ChatRecord>()
                    .name("messages")
                    .create(wtxn)
                    .map(CommitOrAbort::<_, ()>::Commit)
            })?
            .unwrap_commit();

        Ok(Self { env, db })
    }

    pub fn add_message(&self, creation: ChatRecordCreation) -> heed::Result<ChatRecord> {
        let mut wtxn = self.env.write_txn()?;

        let id = self.db.last(&wtxn)?.map_or(1, |(last_id, _)| last_id + 1);
        let record = creation.into_record(id);
        self.db.put(&mut wtxn, &id, &record)?;

        wtxn.commit()?;
        Ok(record)
    }

    pub fn find_message(&self, id: u64) -> heed::Result<Option<ChatRecord>> {
        let rtxn = self.env.read_txn()?;
        self.db.get(&rtxn, &id)
    }

    pub fn delete_message(&self, id: u64) -> heed::Result<bool> {
        let mut wtxn = self.env.write_txn()?;
        let removed = self.db.delete(&mut wtxn, &id)?;
        wtxn.commit()?;
        Ok(removed)
    }

    pub fn global_messages(&self, limit: usize) -> heed::Result<Vec<ChatRecord>> {
        self.collect(limit, |record| record.kind == ChatKind::Global)
    }

    pub fn club_messages(&self, club_id: u64, limit: usize) -> heed::Result<Vec<ChatRecord>> {
        self.collect(limit, |record| {
            record.kind == ChatKind::Club && record.club_id == Some(club_id)
        })
    }

    pub fn club_announcements(&self, club_id: u64, limit: usize) -> heed::Result<Vec<ChatRecord>> {
        self.collect(limit, |record| {
            record.kind == ChatKind::Announcement && record.club_id == Some(club_id)
        })
    }

    fn collect(
        &self,
        limit: usize,
        keep: impl Fn(&ChatRecord) -> bool,
    ) -> heed::Result<Vec<ChatRecord>> {
        let rtxn = self.env.read_txn()?;
        let mut records = Vec::new();

        for entry in self.db.iter(&rtxn)? {
            let record = entry?.1;
            if keep(&record) {
                records.push(record);
            }
        }

        if records.len() > limit {
            records.drain(0..records.len() - limit);
        }

        Ok(records)
    }
}

impl ChatRecordCreation {
    fn into_record(self, id: u64) -> ChatRecord {
        let sent = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        ChatRecord {
            id,
            club_id: self.club_id,
            kind: self.kind,
            title: self.title,
            message: self.message,
            sent,
            user_id: self.user_id,
            username: self.username,
        }
    }
}

impl BytesEncode<'_> for ChatRecord {
    type EItem = Self;

    fn bytes_encode(
        item: &Self::EItem,
    ) -> Result<Cow<'_, [u8]>, Box<dyn std::error::Error + Send + Sync>> {
        let config = bincode::config::standard();
        let bytes = bincode::serde::encode_to_vec(item, config)?;
        Ok(Cow::Owned(bytes))
    }
}

impl<'a> BytesDecode<'a> for ChatRecord {
    type DItem = Self;

    fn bytes_decode(
        bytes: &'a [u8],
    ) -> Result<Self::DItem, Box<dyn std::error::Error + Send + Sync>> {
        let config = bincode::config::standard();
        let (record, _) = bincode::serde::decode_from_slice(bytes, config)?;
        Ok(record)
    }
}
