use chrono::{Duration, Utc};
use jsonwebtoken::{
    decode, encode, errors::Error, Algorithm, DecodingKey, EncodingKey, Header, Validation,
};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Admin = 1,
    Member = 2,
    Guest = 3,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: u64,
    pub role: Role,
    pub exp: usize,
}

pub fn create_jwt(user_id: u64, role: Role) -> Result<String, Error> {
    let expiration = Utc::now()
        .checked_add_signed(Duration::hours(168))
        .expect("valid timestamp")
        .timestamp() as usize;

    let claims = Claims {
        sub: user_id,
        role,
        exp: expiration,
    };

    let key = EncodingKey::from_secret(&get_jwt_bytes())?;
    encode(&Header::default(), &claims, &key)
}

pub fn verify_jwt(token: &str) -> Result<Claims, Error> {
    let key = DecodingKey::from_secret(&get_jwt_bytes())?;
    let token_data = decode::<Claims>(
        token,
        &key,
        &Validation::new(Algorithm::HS256),
    )?;

    Ok(token_data.claims)
}

pub fn get_jwt_bytes() -> Vec<u8> {
    let home_dir = home::home_dir().expect("could not find home directory =[");
    let jwt_path = home_dir.join(".clubs/accounting/jwt/bytes");

    if jwt_path.exists() {
        fs::read(&jwt_path).expect("failed to read jwt bytes")
    } else {
        let mut secret = vec![0u8; 32];
        OsRng.fill_bytes(&mut secret);

        if let Some(parent) = jwt_path.parent() {
            fs::create_dir_all(parent).expect("failed to create jwt directory");
        }

        fs::write(&jwt_path, &secret).expect("failed to write jwt bytes");

        secret
    }
}
