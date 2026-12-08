use crate::accounting::account::DefaultCipherSuite;
use crate::accounting::admin::promote_admin;
use crate::accounting::database::account_db::AccountsDB;
use crate::accounting::database::emailid_db::EmailIdDB;
use crate::accounting::database::usernameid_db::UsernameIdDB;
use crate::accounting::jwt::Role;
use crate::accounting::login::api::finish::login_finish;
use crate::accounting::login::api::start::login_start;
use crate::accounting::signup::api::finish::signup_finish;
use crate::accounting::signup::api::start::signup_start;
use crate::accounting::username::get_username;
use crate::chat::messagesdb::MessagesDB;
use crate::clubs::api::approve_club::approve_club;
use crate::clubs::api::clear_applications::clear_applications;
use crate::clubs::api::clear_pending::clear_pending;
use crate::clubs::api::club_members::club_members;
use crate::clubs::api::clubs_to_approve::clubs_to_approve;
use crate::clubs::api::delete_announcement::delete_announcement;
use crate::clubs::api::deny_club::deny_club;
use crate::clubs::api::join_club::join_club;
use crate::clubs::api::leave_club::leave_club;
use crate::clubs::api::my_clubs::my_clubs;
use crate::clubs::api::promote_admin::promote_admin as promote_club_admin;
use crate::clubs::api::remove_member::remove_member;
use crate::clubs::api::set_club_details::set_club_details;
use crate::clubs::api::public_clubs::public_clubs;
use crate::clubs::api::create_club_request::create_club;
use crate::clubs::clubiddb::ClubIdDB;
use crate::clubs::clubsdb::ClubsDB;
use axum::routing::{get, post};
use axum::{Extension, Router};
use axum_governor::{GovernorConfigBuilder, GovernorLayer, PeerIp, Quota, nz};
use opaque_ke::{ServerLogin, ServerSetup};
use socketioxide::SocketIo;
use tower_http::cors::CorsLayer;
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::net::TcpListener;
use tokio::sync::OnceCell;

static ADMIN_TOKEN: OnceLock<String> = OnceLock::new();

static ACCOUNTS_DB: OnceCell<AccountsDB> = OnceCell::const_new();
static EMAILID_DB: OnceCell<EmailIdDB> = OnceCell::const_new();
static USERNAMEID_DB: OnceCell<UsernameIdDB> = OnceCell::const_new();
static CLUBS_DB: OnceCell<ClubsDB> = OnceCell::const_new();
static CLUBID_DB: OnceCell<ClubIdDB> = OnceCell::const_new();
static MESSAGES_DB: OnceCell<MessagesDB> = OnceCell::const_new();

pub mod accounting;
pub mod chat;
pub mod clubs;

struct AppState {
    accounts_db: Arc<AccountsDB>,
    email_db: Arc<EmailIdDB>,
    username_db: Arc<UsernameIdDB>,
    clubs_db: Arc<ClubsDB>,
    clubid_db: Arc<ClubIdDB>,
    messages_db: Arc<MessagesDB>,
    setup: Arc<ServerSetup<DefaultCipherSuite>>,
    pub ongoing_logins: Mutex<HashMap<String, (ServerLogin<DefaultCipherSuite>, u64, Role)>>,
}

#[tokio::main]
async fn main() {
    ACCOUNTS_DB
        .get_or_init(|| async {
            AccountsDB::new().expect("failed to initialize accounts database")
        })
        .await;
    EMAILID_DB
        .get_or_init(|| async { EmailIdDB::new().expect("failed to initialize email database") })
        .await;
    USERNAMEID_DB
        .get_or_init(|| async {
            UsernameIdDB::new().expect("failed to initialize username database")
        })
        .await;
    CLUBS_DB
        .get_or_init(|| async { ClubsDB::new().expect("failed to initialize clubs database") })
        .await;
    CLUBID_DB
        .get_or_init(|| async { ClubIdDB::new().expect("failed to initialize clubid database") })
        .await;
    MESSAGES_DB
        .get_or_init(|| async { MessagesDB::new().expect("failed to initialize messages database") })
        .await;
    ADMIN_TOKEN.get_or_init(make_admin_token);

    let acc_db_ref = ACCOUNTS_DB.get().expect("database was never initialized");
    let emailid_db_ref = EMAILID_DB.get().expect("database was never initialized");
    let userid_db_ref = USERNAMEID_DB.get().expect("database was never initialized");
    let clubs_db_ref = CLUBS_DB.get().expect("database was never initialized");
    let clubid_db_ref = CLUBID_DB.get().expect("database was never initialized");
    let messages_db_ref = MESSAGES_DB.get().expect("database was never initialized");

    let server_setup = get_server_setup();

    let state = Arc::new(AppState {
        accounts_db: Arc::new(AccountsDB {
            env: acc_db_ref.env.clone(),
            db: acc_db_ref.db,
        }),
        email_db: Arc::new(EmailIdDB {
            env: emailid_db_ref.env.clone(),
            db: emailid_db_ref.db,
        }),
        username_db: Arc::new(UsernameIdDB {
            env: userid_db_ref.env.clone(),
            db: userid_db_ref.db,
        }),
        clubs_db: Arc::new(ClubsDB {
            env: clubs_db_ref.env.clone(),
            db: clubs_db_ref.db,
        }),
        clubid_db: Arc::new(ClubIdDB {
            env: clubid_db_ref.env.clone(),
            db: clubid_db_ref.db,
        }),
        messages_db: Arc::new(MessagesDB {
            env: messages_db_ref.env.clone(),
            db: messages_db_ref.db,
        }),
        setup: Arc::new(server_setup),
        ongoing_logins: Mutex::new(HashMap::new()),
    });

    let governor = GovernorConfigBuilder::default()
        .with_extractor(PeerIp::default())
        .expect_connect_info()
        .quota_default(Quota::requests_per_second(nz!(2u32)))
        .finish()
        .unwrap();
    let promote = GovernorConfigBuilder::default()
        .with_extractor(PeerIp::default())
        .expect_connect_info()
        .quota_default(Quota::requests_per_hour(nz!(2u32)))
        .finish()
        .unwrap();
    let (socket_layer, io) = SocketIo::builder().with_state(state.clone()).build_layer();
    chat::setup(io);

    let app = Router::new()
        .route("/api/admin/promote", post(promote_admin))
        // .layer(GovernorLayer::new(promote))
        .route("/api/signup/start", post(signup_start))
        .route("/api/signup/finish", post(signup_finish))
        .route("/api/clubs/create", post(create_club))
        .route("/api/clubs/pending", get(clubs_to_approve))
        .route("/auth/login/start", post(login_start))
        .route("/auth/login/finish", post(login_finish))
        .route("/api/clubs/approve", post(approve_club))
        .route("/api/clubs/deny", post(deny_club))
        .route("/api/clubs/public", get(public_clubs))
        .route("/api/clubs/join", post(join_club))
        .route("/api/clubs/leave", post(leave_club))
        .route("/api/clubs/mine", get(my_clubs))
        .route("/api/clubs/members", post(club_members))
        .route("/api/clubs/members/remove", post(remove_member))
        .route("/api/clubs/announcements/delete", post(delete_announcement))
        .route("/api/clubs/applications/clear", post(clear_applications))
        .route("/api/clubs/pending/clear", post(clear_pending))
        .route("/api/clubs/members/promote", post(promote_club_admin))
        .route("/api/clubs/details", post(set_club_details))
        .route("/api/username", get(get_username))
        // .layer(GovernorLayer::new(governor))
        .layer(Extension(state))
        .layer(socket_layer)
        .layer(CorsLayer::permissive());

    let listener = match TcpListener::bind("0.0.0.0:12212").await {
        Ok(l) => l,
        Err(_) => {
            println!("smth is stealing my port :<");
            return;
        }
    };

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .expect(
        "app start failed, is the port taken? no then the tcplistener wouldn't bind nvm idk :P",
    );
}

fn get_server_setup() -> ServerSetup<DefaultCipherSuite> {
    let home_dir = home::home_dir().expect("could not find home directory =[");
    let key_dir = home_dir.join(".clubs/accounting/server_setup/key");
    if key_dir.exists() {
        let bytes = std::fs::read(key_dir).expect("failed to read server_setup key");
        ServerSetup::<DefaultCipherSuite>::deserialize(&bytes)
            .expect("failed to deserialize server_setup key")
    } else {
        let mut rng = OsRng;
        let setup = ServerSetup::<DefaultCipherSuite>::new(&mut rng);
        if let Some(parent) = key_dir.parent() {
            std::fs::create_dir_all(parent).expect("failed to create server_setup directory");
        }
        std::fs::write(&key_dir, setup.serialize()).expect("failed to write server_setup key");
        setup
    }
}

fn make_admin_token() -> String {
    let mut key = [0u8; 256];
    OsRng.fill_bytes(&mut key);
    let hash = Sha256::digest(&key);
    let hex_hash: String = hash.iter().map(|b| format!("{:02x}", b)).collect();
    println!("admin-token is {} :0", hex_hash);
    hex_hash
}
