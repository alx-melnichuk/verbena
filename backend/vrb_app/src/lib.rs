use std::{env, fs, io};

use actix_cors::Cors;
use actix_multipart::form::tempfile::TempFileConfig;
use actix_web::{
    App, HttpServer, http, middleware,
    web::{Data, ServiceConfig},
};
use dotenv;
use env_logger;
use rustls::{ServerConfig, crypto, pki_types};
use rustls_pemfile::{certs, pkcs8_private_keys};
use sqlx::PgPool;
use utoipa::OpenApi;
use utoipa_rapidoc::RapiDoc;
use utoipa_redoc::{Redoc, Servable};
use utoipa_swagger_ui::SwaggerUi;
use vrb_authent;
use vrb_chats;
use vrb_db::db;
use vrb_profiles::{self, profile_controller};
use vrb_streams::{self, config_strm, stream_controller};
#[cfg(not(feature = "mockdata"))]
use vrb_tools::send_email::mailer::impls::MailerApp;
#[cfg(feature = "mockdata")]
use vrb_tools::send_email::mailer::tests::MailerApp;
use vrb_tools::{config_app, send_email::config_smtp, ssl_acceptor};

pub(crate) mod static_controller;
pub mod swagger_docs;

pub async fn server_run(pg_pool_opt: Option<PgPool>) -> std::io::Result<()> {
    #[cfg(feature = "mockdata")]
    #[rustfmt::skip]
    assert!(false, "Launch in \"mockdata\" mode! Disable \"default=[test, mockdata]\" in Cargo.toml.");

    dotenv::dotenv().expect("Failed to read .env file");

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,actix_web=info,verbena=info")).init();

    let config_app = config_app::ConfigApp::init_by_env();
    eprintln!("Starting server {}", &config_app.app_domain);
    eprintln!("Configuring database.");

    let db_pool = match pg_pool_opt {
        Some(pg_pool) => pg_pool,
        None => {
            let db_url = env::var("DATABASE_URL").expect("Env \"DATABASE_URL\" not found.");
            let max_conn: u32 = env::var("DB_POOL_MAX_CONN").unwrap_or("0".into()).trim().parse().unwrap();
            let min_conn: u32 = env::var("DB_POOL_MIN_CONN").unwrap_or("0".into()).trim().parse().unwrap();
            let acquire_timeout: u64 = env::var("DB_POOL_ACQUIRE_TIMEOUT").unwrap_or("0".into()).trim().parse().unwrap();
            let idle_timeout: u64 = env::var("DB_POOL_IDLE_TIMEOUT").unwrap_or("0".into()).trim().parse().unwrap();
            let max_lifetime: u64 = env::var("DB_POOL_MAX_LIFETIME").unwrap_or("0".into()).trim().parse().unwrap();

            db::init_db_pool(&db_url, max_conn, min_conn, acquire_timeout, idle_timeout, max_lifetime)
                .await
                .expect("Failed to create pool_db")
        }
    };
    let pool_options = db_pool.options();
    eprintln!("db_pool.max_conn: {}", pool_options.get_max_connections());

    // Execute all unapplied migrations for a given migration source
    let _ = db::run_migration_db(&db_pool).await;

    let num_workers = config_app.app_num_workers.unwrap_or_default();
    let worker_count = std::thread::available_parallelism()?.get();
    #[rustfmt::skip]
    let workers = if 0 < num_workers && num_workers <= worker_count { num_workers } else { 0 };
    eprintln!("workers: {}", workers);

    let config_app2 = config_app.clone();
    #[rustfmt::skip]
    let mut srv = HttpServer::new(move || {
        let cors = create_cors(config_app2.clone());
        let mut app = App::new().wrap(cors).wrap(middleware::Logger::default());
        app = app.app_data(Data::new(db_pool.clone()));

        //   Addendum: ConfigApp, TempFileConfig, ConfigSmtp, MailerApp.
        app = app.configure(|config| configure_data_and_server(config));

        // Adding data for the controller of "vrb_authent" library.
        //   Addendum: ConfigJwt, UserDb, UserRegistrDb, UserRecoveryDb.
        //   Use: ConfigApp, ConfigSmtp, mailer.
        app = app.configure(|config| vrb_authent::configure_data_and_server(config, &db_pool));

        // Adding data for the controller of "vrb_profiles" library.
        //   Addendum: ConfigPrfl, ProfileDb.
        //   Use: UserDb, UserRegistrDb.
        app = app.configure(|config| vrb_profiles::configure_data_and_server(config, &db_pool));

        // Adding data for the controller of "vrb_streams" library.
        //   Addendum: ConfigStrm, StreamDb.
        app = app.configure(|config| vrb_streams::configure_data_and_server(config, &db_pool));

        let config_strm = config_strm::ConfigStrm::init_by_env();
        // Create the file deletion function by the specified path of the alias file.
        let profile_delete_fn = Box::new(move |file_items: &[String]| {
            let mut result: usize = 0;
            for alias_logo in file_items { // Delete logo-files with replacement of alias in the file name.
                result += stream_controller::remove_logo_file_list(&[alias_logo.clone()], &config_strm.strm_logo_files_dir);
            }
            result
        });
        let profile_delete = profile_controller::ProfileDelete { action: profile_delete_fn };
        app = app.app_data(Data::new(profile_delete));

        // Adding data for the controller of "vrb_chats" library.
        //   Addendum: ConfigJwt, ChatMessageDb.
        //   Use: ConfigJwt, UserDb.
        app = app.configure(|config| vrb_chats::configure_data_and_server(config , &db_pool));

        app
    });

    if config_app::PROTOCOL_HTTP == config_app.app_protocol {
        srv = srv.bind((config_app.app_host.as_str(), config_app.app_port))?;
    } else {
        let builder = ssl_acceptor::create_ssl_acceptor_builder(&config_app.app_certificate, &config_app.app_private_key);
        srv = srv.bind_openssl((config_app.app_host.as_str(), config_app.app_port), builder)?;
    }

    if workers > 0 {
        srv = srv.workers(workers);
    }

    srv.run().await
}

pub fn configure_data_and_server(config: &mut ServiceConfig) {
    let config_app = config_app::ConfigApp::init_by_env();
    // Creating temporary directory.
    let dir_tmp = config_app.app_dir_tmp.clone();
    fs::create_dir_all(&dir_tmp).expect(&format!("Error when creating the \"{}\" directory:", &dir_tmp));

    // Make instance variable of ApiDoc so all worker threads gets the same instance.
    let openapi = swagger_docs::ApiDoc::openapi();

    // Add documentation service "Redoc" and "RapiDoc".
    config
        .service(Redoc::with_url("/redoc", openapi.clone()))
        .service(RapiDoc::new("/api-docs/openapi.json").path("/rapidoc"))
        // Add documentation service "SwaggerUi".
        .service(SwaggerUi::new("/swagger-ui/{_:.*}").url("/api-docs/openapi.json", openapi.clone()));

    let app_dir_tmp = config_app.app_dir_tmp.clone();

    // used: user_recovery_controller, user_registr_controller, static_controller
    config.app_data(Data::new(config_app.clone()));

    let temp_file_config = TempFileConfig::default().clone().directory(app_dir_tmp);
    // Used "actix-multipart" to upload files. TempFileConfig.from_req()
    config.app_data(Data::new(temp_file_config));

    let config_smtp = config_smtp::ConfigSmtp::init_by_env();
    // used: stream_controller
    config.app_data(Data::new(config_smtp.clone()));

    // used: user_recovery_controller, user_registr_controller
    let mailer = MailerApp::new(config_smtp);
    config.app_data(Data::new(mailer));

    // Add configuration of internal services.
    config.configure(|config| static_controller::configure(config, config_app));
}

pub fn create_cors(config_app: config_app::ConfigApp) -> Cors {
    let app_domain = config_app.app_domain;
    // Maximum number of seconds the results can be cached.
    let app_max_age = config_app.app_max_age;
    let cors_allowed_origin: Vec<&str> = config_app.app_allowed_origin.split(',').collect();

    let mut cors = Cors::default()
        // Add primary domain.
        .allowed_origin(&app_domain)
        // .allowed_origin("https://fonts.googleapis.com")
        .allowed_methods(vec!["GET", "POST", "PUT", "DELETE", "OPTIONS"])
        .allowed_headers(vec![
            http::header::AUTHORIZATION,
            http::header::ACCEPT,
            http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
        ])
        .allowed_header(http::header::CONTENT_TYPE)
        .max_age(app_max_age);

    // Add additional domains.
    if cors_allowed_origin.len() > 0 {
        for allowed_origin in cors_allowed_origin.into_iter() {
            let allowed_origin_val = allowed_origin.trim();
            if allowed_origin_val.len() > 0 {
                cors = cors.allowed_origin(allowed_origin_val);
            }
        }
    }
    cors
}

pub fn create_tls_config(path_certificate: &str, path_private_key: &str) -> ServerConfig {
    crypto::aws_lc_rs::default_provider().install_default().unwrap();

    let mut certs_file = io::BufReader::new(fs::File::open(path_certificate).unwrap()); // "cert.pem"
    let mut key_file = io::BufReader::new(fs::File::open(path_private_key).unwrap()); // "key.pem"

    // load TLS certs and key
    // to create a self-signed temporary cert for testing:
    // `openssl req -x509 -newkey rsa:4096 -nodes -keyout key.pem -out cert.pem -days 365 -subj '/CN=localhost'`
    let tls_certs = certs(&mut certs_file).collect::<Result<Vec<_>, _>>().unwrap();
    let tls_key = pkcs8_private_keys(&mut key_file).next().unwrap().unwrap();

    // set up TLS config options
    let tls_config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(tls_certs, pki_types::PrivateKeyDer::Pkcs8(tls_key))
        .unwrap();
    tls_config
}
