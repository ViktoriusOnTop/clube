use heed::{BytesDecode, BytesEncode};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClubRole {
    Admin,
    Owner,
    Member,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Club {
    pub id: u64,
    pub created: u64,
    pub name: String,
    pub about: String,
    pub location: String,
    pub times: Vec<String>,
    pub categories: Vec<String>,
    pub owner_id: HashSet<u64>,
    pub member_ids: HashSet<u64>,
    pub admin_ids: HashSet<u64>,
    pub is_approved: bool,
    pub approved_at: Option<u64>,
    pub approved_by: Option<u64>,
    pub is_rejected: bool,
    pub rejected_at: Option<u64>,
    pub rejected_by: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClubPublic {
    pub id: u64,
    pub created: u64,
    pub name: String,
    pub about: String,
    pub location: String,
    pub times: Vec<String>,
    pub categories: Vec<String>,
    pub owner_id: HashSet<u64>,
    pub member_ids: HashSet<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClubCreation {
    pub name: String,
    pub about: String,
    pub owner_id: HashSet<u64>,
}

impl ClubCreation {
    pub fn into_club(self, id: u64) -> Club {
        let created = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let member_ids = HashSet::new();

        Club {
            id,
            created,
            name: self.name,
            about: self.about,
            location: String::new(),
            times: Vec::new(),
            categories: Vec::new(),
            owner_id: self.owner_id,
            member_ids,
            admin_ids: HashSet::new(),
            is_approved: false,
            approved_at: None,
            approved_by: None,
            is_rejected: false,
            rejected_at: None,
            rejected_by: None,
        }
    }
}

impl Club {
    pub fn role_of(&self, user_id: u64) -> Option<ClubRole> {
        if self.owner_id.contains(&user_id) {
            Some(ClubRole::Owner)
        } else if self.admin_ids.contains(&user_id) {
            Some(ClubRole::Admin)
        } else if self.member_ids.contains(&user_id) {
            Some(ClubRole::Member)
        } else {
            None
        }
    }
}

impl BytesEncode<'_> for Club {
    type EItem = Self;

    fn bytes_encode(
        item: &Self::EItem,
    ) -> Result<Cow<'_, [u8]>, Box<dyn std::error::Error + Send + Sync>> {
        let config = bincode::config::standard();
        let bytes = bincode::serde::encode_to_vec(item, config)?;
        Ok(Cow::Owned(bytes))
    }
}

impl<'a> BytesDecode<'a> for Club {
    type DItem = Self;

    fn bytes_decode(
        bytes: &'a [u8],
    ) -> Result<Self::DItem, Box<dyn std::error::Error + Send + Sync>> {
        let config = bincode::config::standard();
        let (club, _) = bincode::serde::decode_from_slice(bytes, config)?;
        Ok(club)
    }
}
