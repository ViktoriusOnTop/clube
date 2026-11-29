pub enum Role{
    Admin = 1,
    Member = 2,
    Guest = 3
}

pub struct Claims{
    pub sub: i64,
    pub role: Role,
    pub exp: usize,
}

pub fn create_jwt(user: i64, role: Role, secret: &[u8]) -> Result<String, Error> {
    let expiration = Utc::now()
        .checked_add_signed(Duration::hours(168))
        .expect("valid timestamp")
        .timestamp() as usize;

    let claims = Claims {
        sub: user_id.to_owned(),
        role: role.to_owned(),
        exp: expiration,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret),
    )
}

pub fn verify_jwt(token: &str, secret: &[u8]) -> Result<Claims, Error> {
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(get_jwt_bytes()),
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
