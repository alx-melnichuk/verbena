use std::{borrow::Cow, env, fs, ops::Deref, path, time::Instant as tm};

use actix_multipart::{
    MultipartError,
    form::{MultipartForm, MultipartFormConfig, json::Json, tempfile::TempFile, text::Text},
};
use actix_web::{
    HttpRequest, HttpResponse, ResponseError, delete,
    error::{InternalError, PayloadError},
    get,
    http::header,
    put, web,
};
use chrono::{DateTime, Utc};
use log::{Level::Info, error, info, log_enabled};
use mime::IMAGE;
use serde_json::{Value, json};
use utoipa;
use vrb_authent::{
    authentication::{Authenticated, RequireAuth},
    user_db::UserDb,
    user_registr_db::UserRegistrDb,
};
#[cfg(not(all(test, feature = "mockdata")))]
use vrb_authent::{user_db::impls::UserDbApp, user_registr_db::impls::UserRegistrDbApp};
#[cfg(all(test, feature = "mockdata"))]
use vrb_authent::{user_db::tests::UserDbApp, user_registr_db::tests::UserRegistrDbApp};
use vrb_common::{
    alias_path::{alias_path_profile, alias_path_stream},
    api_error::ApiError,
    consts, err,
    profile::{PROFILE_LOCALE_DEF, PROFILE_THEME_DARK, PROFILE_THEME_LIGHT_DEF},
    validators::{self, ValidationChecks, Validator, msg_validation},
};
use vrb_db::enm_user_role::UserRole;
use vrb_tools::{cdis::coding, hash_tools, loading::dynamic_image};

#[cfg(not(all(test, feature = "mockdata")))]
use crate::profile_db::impls::ProfileDbApp;
#[cfg(all(test, feature = "mockdata"))]
use crate::profile_db::tests::ProfileDbApp;
use crate::{
    config_prfl::{self, ConfigPrfl},
    profile_db::ProfileDb,
    profile_models::{
        ModifyUserProfile, ModifyUserProfileDto, NewPasswordUserProfileDto, ProfileConfigDto, UserProfile, UserProfileDto,
        UserProfileMiniDto,
    },
};

pub fn configure(config: &mut web::ServiceConfig) {
    // Get the configuration for "Profile".
    let config_prfl = ConfigPrfl::init_by_env();

    config
        // GET /api/profiles/{id}
        .service(get_profile_by_id)
        // GET /api/profiles_mini/{id}
        .service(get_profile_mini_by_id)
        // GET /api/profiles_config
        .service(get_profile_config)
        // GET /api/profiles_current
        .service(get_profile_current)
        // PUT /api/profiles_new_password
        .service(put_profile_new_password)
        // DELETE /api/profiles/{id}
        .service(delete_profile)
        // DELETE /api/profiles_current
        .service(delete_profile_current);

    // PUT /api/profile
    config_put_profile(config, config_prfl);
}

pub fn config_put_profile(config: &mut web::ServiceConfig, config_prfl: ConfigPrfl) {
    // Maximum size for avatar files.
    let avatar_max_size: usize = config_prfl.prfl_avatar_max_size.try_into().unwrap();

    let resource = web::resource("/api/profiles");
    #[rustfmt::skip]
    let resource = if avatar_max_size > 0 {
        resource.app_data(MultipartFormConfig::default().total_limit(avatar_max_size).error_handler(multipart_handler_prfl_avatar))
    } else { resource };
    #[rustfmt::skip]
    config.service(
        resource.wrap(RequireAuth::allowed_roles(RequireAuth::all_roles())).route(web::put().to(put_profile)),
    );
}

fn multipart_handler_prfl_avatar(err: MultipartError, req: &HttpRequest) -> actix_web::Error {
    if matches!(&err, MultipartError::Payload(PayloadError::Overflow)) {
        // Get the configuration for "Streams".
        let config_prfl_opt = req.app_data::<web::Data<ConfigPrfl>>().map(|d| d.as_ref());
        // Maximum size for logo files.
        #[rustfmt::skip]
        let avatar_max_size = if config_prfl_opt.is_some() { config_prfl_opt.unwrap().prfl_avatar_max_size } else { 0 };

        let json = json!({"maxFileSize": avatar_max_size });
        error!("{}.{}; {}", 413, err::MSG_FILE_TOO_LARGE, json.to_string());
        let err2 = ApiError::new(413, err::MSG_FILE_TOO_LARGE) // 413
            .add_param(Cow::Borrowed("invalidFileSize"), &json);
        InternalError::from_response(err, ApiError::error_response(&err2)).into()
    } else {
        err.into()
    }
}

fn get_file_name(user_id: i32, date_time: DateTime<Utc>) -> String {
    format!("{}_{}", user_id, coding::encode(date_time, 1))
}
fn get_logo_files_dir() -> String {
    // Directory for storing logo files.
    let logo_files_dir = env::var(consts::STRM_LOGO_FILES_DIR).unwrap_or(consts::LOGO_FILES_DIR.to_string());
    let path_dir: path::PathBuf = path::PathBuf::from(logo_files_dir).iter().collect();
    path_dir.to_str().unwrap().to_string()
}
/** Delete all specified logo files in the given list. */
fn remove_stream_logo_files1(path_file_img_list: &[String], strm_logo_files_dir: &str) -> usize {
    let mut result = 0;
    let alias_path_strm = alias_path_stream::AliasStrm::new(strm_logo_files_dir);
    let alias_strm = alias_path_strm.as_ref();

    // Remove files from the resulting list of stream logo files.
    for path_file_img in path_file_img_list {
        // If the file path starts with alice, then the file corresponds to the entity type.
        // And only then can the file be deleted.
        if !alias_strm.starts_with_alias(path_file_img) {
            continue;
        }
        // If the image file name starts with the specified alias, then delete the file.
        // Return file path prefix instead of alias.
        let full_path_logo = alias_strm.alias_to_path(&path_file_img);
        let res_remove = std::fs::remove_file(&full_path_logo);
        if let Err(err) = res_remove {
            error!("{} remove_file({}): error: {:?}", "remove_stream_logo_files1()", &full_path_logo, err);
        } else {
            result += 1;
        }
    }
    result
}
// Convert the file to another mime type.
#[rustfmt::skip]
fn convert_avatar_file(file_img_path: &str, config_prfl: config_prfl::ConfigPrfl, name: &str) -> Result<Option<String>, String> {
    let path: path::PathBuf = path::PathBuf::from(&file_img_path);
    let file_source_ext = path.extension().map(|s| s.to_str().unwrap().to_string()).unwrap();
    let img_file_ext = config_prfl.prfl_avatar_ext.clone().unwrap_or(file_source_ext);
    // If you need to save in the specified format or convert
    // to the specified size (img_max_width > 0 || img_max_height > 0), then do the following.
    if config_prfl.prfl_avatar_ext.is_some()
        || config_prfl.prfl_avatar_max_width > 0
        || config_prfl.prfl_avatar_max_height > 0
    {
        // Convert the file to another mime type.
        let path_file = dynamic_image::convert_file(
            &file_img_path,
            &img_file_ext,
            config_prfl.prfl_avatar_max_width,
            config_prfl.prfl_avatar_max_height,
        )?;
        if !path_file.eq(&file_img_path) {
            if let Err(err) = std::fs::remove_file(file_img_path) {
                error!("{} remove_file({}): error: {:?}", name, file_img_path, err);
            }
        }
        Ok(Some(path_file))
    } else {
        Ok(None)
    }
}

// ** Section: get_profile_by_id **

/// get_profile_by_id
///
/// Search for a user profile by its ID.
///
/// One could call with following curl.
/// ```text
/// curl -i -X GET http://127.0.0.1:8080/api/profiles/1
/// ```
///
/// Return the found specified user (`UserProfileDto`) with status 200 or 204 (no content) if the user is not found.
///
/// The "admin" role is required.
///
#[utoipa::path(
    responses(
        (status = 200, description = "A user with the specified ID was found.", body = UserProfileDto,
            examples(
            ("with_avatar" = (summary = "with an avatar", description = "User profile with avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(1, "Emma_Johnson", "Emma_Johnson@gmail.us", UserRole::User, Some("/avatar/1234151234.png"),
                    Some("Description Emma_Johnson"), Some(PROFILE_THEME_LIGHT_DEF), Some(PROFILE_LOCALE_DEF), Some(json!({"param1": 1}))))
            ))),
            ("without_avatar" = (summary = "without avatar", description = "User profile without avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(2, "James_Miller", "James_Miller@gmail.us", UserRole::User, None, None, Some(PROFILE_THEME_DARK),
                    Some(PROFILE_LOCALE_DEF), Some(json!({"param2": 2}))))
            )))),
        ),
        (status = 204, description = "The user with the specified ID was not found."),
        (status = 401, description = "An authorization token is required.", body = ApiError,
            example = json!(ApiError::new(401, err::MSG_MISSING_TOKEN))),
        (status = 403, description = "Access denied: insufficient user rights.", body = ApiError,
            example = json!(ApiError::new(403, err::MSG_ACCESS_DENIED))),
        (status = 404, description = "Error parsing input parameter. `curl -i -X GET http://127.0.0.1:8080/api/profiles/2a`",
            body = ApiError, example = json!(ApiError::new(404, "can not parse \"2a\" to a u32"))),
        (status = 507, description = "Database error.", body = ApiError,
            example = json!(ApiError::create(507, err::MSG_DATABASE, "Error while querying the database."))),
    ),
    params(("id", description = "Unique user ID.")),
    security(("bearer_auth" = [])),
)]
// GET /api/profiles/{id}
#[get("/api/profiles/{id}", wrap = "RequireAuth::allowed_roles(RequireAuth::admin_role())")]
pub async fn get_profile_by_id(
    user_db: web::Data<UserDbApp>,
    profile_db: web::Data<ProfileDbApp>,
    user_id: web::Path<u32>,
) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };
    // Get data from request.
    let user_id: i32 = user_id.into_inner().try_into().unwrap();

    // Find user by id.
    let opt_user = user_db.get_user_by_id(user_id, false).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    let mut opt_user_profile_dto: Option<UserProfileDto> = None;

    if let Some(user) = opt_user {
        let user_profile = UserProfile::from(user);
        let mut user_profile_dto = UserProfileDto::from(user_profile);

        // Find profile by user id.
        let opt_profile = profile_db.get_profile_by_id(user_id).await.map_err(|e| {
            error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
            ApiError::create(507, err::MSG_DATABASE, &e) // 507
        })?;

        if let Some(profile) = opt_profile {
            user_profile_dto.update_profile(profile);
        }
        opt_user_profile_dto = Some(user_profile_dto);
    }

    if let Some(timer) = timer {
        info!("get_profile_by_id() time: {}", format!("{:.2?}", timer.elapsed()));
    }
    if let Some(user_profile_dto) = opt_user_profile_dto {
        Ok(HttpResponse::Ok().json(user_profile_dto)) // 200
    } else {
        Ok(HttpResponse::NoContent().finish()) // 204
    }
}

// ** Section: get_profile_mini_by_id **

/// get_profile_mini_by_id
///
/// Get mini profile data of a user by user ID.
///
/// One could call with following curl.
/// ```text
/// curl -i -X GET http://127.0.0.1:8080/api/profiles_mini/1
/// ```
///
/// Return the found specified user (`UserProfileMiniDto`) with status 200 or 204 (no content) if the user is not found.
///
/// No authorization required.
///
#[utoipa::path(
    responses(
        (status = 200, description = "Minimum profile data for the user with the specified ID.", body = UserProfileMiniDto,
            examples(
            ("with_avatar" = (summary = "with an avatar", description = "Mini user profile with avatar.",
                value = json!(UserProfileMiniDto::from(
                UserProfile::new(1, "Emma_Johnson", "Emma_Johnson@gmail.us", UserRole::User, Some("/avatar/1234151431.png"),
                    None, None, None, None))
            ))),
            ("without_avatar" = (summary = "without avatar", description = "Mini user profile without avatar.",
                value = json!(UserProfileMiniDto::from(
                UserProfile::new(2, "James_Miller", "James_Miller@gmail.us", UserRole::User, None, None, None, None, None))
            )))),
        ),
        (status = 204, description = "The user with the specified ID was not found."),
        (status = 404, description = "Error parsing input parameter. `curl -i -X GET http://127.0.0.1:8080/api/profiles_mini/2a`",
            body = ApiError, example = json!(ApiError::new(404, "can not parse \"2a\" to a u32"))),
        (status = 507, description = "Database error.", body = ApiError,
            example = json!(ApiError::create(507, err::MSG_DATABASE, "Error while querying the database."))),
    ),
    params(("id", description = "Unique user ID.")),
)]
// GET /api/profiles_mini/{id}
#[get("/api/profiles_mini/{id}")]
pub async fn get_profile_mini_by_id(
    profile_db: web::Data<ProfileDbApp>,
    user_id: web::Path<u32>,
) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };
    // Get data from request.
    let user_id: i32 = user_id.into_inner().try_into().unwrap();

    // Find profile by user id.
    let opt_user_profile = profile_db.get_user_profile_by_id(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    if let Some(timer) = timer {
        info!("get_profile_mini_by_id() time: {}", format!("{:.2?}", timer.elapsed()));
    }
    if let Some(user_profile) = opt_user_profile {
        let user_profile_mini_dto: UserProfileMiniDto = user_profile.into();
        Ok(HttpResponse::Ok().json(user_profile_mini_dto)) // 200
    } else {
        Ok(HttpResponse::NoContent().finish()) // 204
    }
}

// ** Section: profiles_config **

/// profiles_config
///
/// Get information about the image configuration settings in the user profile (`ProfileConfigDto`).
///
/// One could call with following curl.
/// ```text
/// curl -i -X GET http://127.0.0.1:8080/api/profiles_config
/// ```
///
/// Returns the configuration settings for the user's profile image (`ProfileConfigDto`) with status 200.
///
/// The structure is returned:
/// ```text
/// {
///   avatar_max_size?: Number,      // optional - Maximum size for avatar files;
///   avatar_valid_types: String[],  //          - List of valid input mime types for avatar files;
/// //                                           ["image/bmp", "image/gif", "image/jpeg", "image/png"]
///   avatar_ext?: String,           // optional - Avatar files will be converted to this MIME type;
/// //                                  Valid values: "image/bmp", "image/gif", "image/jpeg", "image/png"
///   avatar_max_width?: Number,     // optional - Maximum width of avatar image after saving;
///   avatar_max_height?: Number,    // optional - Maximum height of avatar image after saving;
/// }
/// ```
///
#[utoipa::path(
    responses(
        (status = 200, description = "Get information about the image configuration settings in the user profile",
            body = ProfileConfigDto,
            examples(
            ("max_config" = (summary = "maximum configuration", description = "Maximum configuration for user image.",
                value = json!(ProfileConfigDto::new(
                    Some(2*1024*1024), ConfigPrfl::image_types(), Some(ConfigPrfl::image_types()[0].clone()), Some(512), Some(512)))
            )),
            ("min_config" = (summary = "minimum configuration", description = "Minimum configuration for user image.",
                value = json!(ProfileConfigDto::new(None, ConfigPrfl::image_types(), None, None, None))
            )), ),
        ),
        (status = 401, description = "An authorization token is required.", body = ApiError,
            example = json!(ApiError::new(401, err::MSG_MISSING_TOKEN))),
    ),
    security(("bearer_auth" = []))
)]
// GET /api/profiles_config
#[get("/api/profiles_config", wrap = "RequireAuth::allowed_roles(RequireAuth::all_roles())")]
pub async fn get_profile_config(config_prfl: web::Data<ConfigPrfl>) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };

    let cfg_prfl = config_prfl;
    #[rustfmt::skip]
    let max_size = if cfg_prfl.prfl_avatar_max_size > 0 { Some(cfg_prfl.prfl_avatar_max_size) } else { None };
    let valid_types = cfg_prfl.prfl_avatar_valid_types.clone();
    let ext = cfg_prfl.prfl_avatar_ext.clone();
    #[rustfmt::skip]
    let max_width = if cfg_prfl.prfl_avatar_max_width > 0 { Some(cfg_prfl.prfl_avatar_max_width) } else { None };
    #[rustfmt::skip]
    let max_height = if cfg_prfl.prfl_avatar_max_height > 0 { Some(cfg_prfl.prfl_avatar_max_height) } else { None };
    // Get configuration data.
    let profile_config_dto = ProfileConfigDto::new(max_size, valid_types, ext, max_width, max_height);

    if let Some(timer) = timer {
        info!("get_profile_config() time: {}", format!("{:.2?}", timer.elapsed()));
    }
    Ok(HttpResponse::Ok().json(profile_config_dto)) // 200
}

// ** Section: get_profile_current **

/// get_profile_current
///
/// Get information about the current user's profile (`UserProfileDto`).
///
/// One could call with following curl.
/// ```text
/// curl -i -X GET http://127.0.0.1:8080/api/profiles_current
/// ```
///
/// Return the current user's profile (`UserProfileDto`) with status 200.
///
/// The "theme" parameter takes values:
/// - "light" light theme;
/// - "dark" dark theme;
///
#[utoipa::path(
    responses(
        (status = 200, description = "Profile information about the current user.", body = UserProfileDto,
            examples(
            ("with_avatar" = (summary = "with an avatar", description = "User profile with avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(1, "Emma_Johnson", "Emma_Johnson@gmail.us", UserRole::User, Some("/avatar/1234151234.png"),
                    Some("Description Emma_Johnson"), Some(PROFILE_THEME_LIGHT_DEF), Some(PROFILE_LOCALE_DEF), None))
            ))),
            ("without_avatar" = (summary = "without avatar", description = "User profile without avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(2, "James_Miller", "James_Miller@gmail.us", UserRole::User, None, None, Some(PROFILE_THEME_DARK),
                    Some(PROFILE_LOCALE_DEF), None))
            )))),
        ),
        (status = 401, description = "An authorization token is required.", body = ApiError,
            example = json!(ApiError::new(401, err::MSG_MISSING_TOKEN))),
        (status = 507, description = "Database error.", body = ApiError,
            example = json!(ApiError::create(507, err::MSG_DATABASE, "Error while querying the database."))),
    ),
    security(("bearer_auth" = []))
)]
// GET /api/profiles_current
#[get("/api/profiles_current", wrap = "RequireAuth::allowed_roles(RequireAuth::all_roles())")]
pub async fn get_profile_current(
    authenticated: Authenticated,
    profile_db: web::Data<ProfileDbApp>,
) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };

    let user = authenticated.deref();
    let user_id = user.id;

    // Find profile by user id.
    let opt_profile = profile_db.get_profile_by_id(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    let user_profile = UserProfile::from(user.clone());
    let mut user_profile_dto = UserProfileDto::from(user_profile);
    if let Some(profile) = opt_profile {
        user_profile_dto.update_profile(profile);
    }

    if let Some(timer) = timer {
        info!("get_profile_current() time: {}", format!("{:.2?}", timer.elapsed()));
    }

    let mut response = HttpResponse::Ok().json(user_profile_dto); // 200
    response
        .head_mut()
        .headers_mut()
        .insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    Ok(response)
}

// ** Section: put_profiles **

#[derive(Debug, MultipartForm, utoipa::ToSchema)]
pub struct ModifyUserProfileForm {
    #[schema(value_type = Option<String>)]
    pub nickname: Option<Text<String>>,
    #[schema(value_type = Option<String>)]
    pub email: Option<Text<String>>,
    #[schema(value_type = Option<UserRole>)]
    pub role: Option<Text<UserRole>>,
    #[schema(value_type = Option<String>)]
    pub descript: Option<Text<String>>,
    #[schema(value_type = Option<String>)]
    pub theme: Option<Text<String>>,
    #[schema(value_type = Option<String>)]
    pub locale: Option<Text<String>>,
    #[multipart(limit = "1KB")]
    #[schema(value_type = Option<Object>)]
    pub settings: Option<Json<Value>>,
    #[schema(value_type = Option<String>, format = Binary, content_media_type = "application/octet-stream")]
    pub avatarfile: Option<TempFile>,
}

/// put_profiles
///
/// Update the current user profile with new data.
///
/// Multipart/form-data is used to transfer data.
///
/// Request structure:
/// ```text
/// {
///   nickname?: String,     // optional - user nickname;
///   email?: String,        // optional - user email;
///   role?: String,         // optional - user role;
///   descript?: String,     // optional - user description;
///   theme?: String,        // optional - default color theme. ('light','dark');
///   locale?: String,       // optional - default locale ('en-US', 'de-DE', 'uk-UA');
///   settings?: JSON,       // optional - default visual interface settings ('{"prop":"str"}');
///   avatarfile?: TempFile, // optional - attached user image file (jpeg,gif,png,bmp);
/// }
/// ```
/// The "settings" field is a serialized object.
/// ```text
/// const settings = {
///   "buttonAppearance":"",
///   "buttonBorder":true,"buttonShape":"0.6rem / 1.5rem",
///   "formFieldAppearance":"outline",
///   "formFieldShape":"0.5rem"
/// };
/// const formData: FormData = new FormData();
/// formData.set("settings", new Blob([JSON.stringify(settings)], { type: "application/json" }));
/// To reset the "settings" value, you need to pass an empty object.
/// ```
/// One could call with following curl.
/// ```text
/// curl -i -X PUT http://127.0.0.1:8080/api/profiles -F "nickname=user200" -F "email=user200@gmail.ua" \
///   -F "descript=Descript"
/// ```
/// Could be called with all fields with the next curl.
/// ```text
/// curl -i -X PUT http://127.0.0.1:8080/api/profiles -F "nickname=user300" -F "email=user300@gmail.ua" \
///   -F "role=user" -F "descript=Descript" -F "theme=dark" -F "locale=en-US"
/// ```
/// Could be called with all fields with the next curl.
/// ```text
/// curl -i -X PUT http://127.0.0.1:8080/api/profiles \
///   -F 'settings={"buttonAppearance":"","buttonBorder":true,"buttonShape":"0.6rem / 1.5rem", \
///   "formFieldAppearance":"outline","formFieldShape":"0.5rem"};type=application/json'
/// ```
/// Passing an empty object to reset the "settings" value.
/// ```text
/// curl -i -X PUT http://127.0.0.1:8080/api/profiles \
///   -F 'settings={};type=application/json'
/// ```
///
/// Additionally, you can specify the name of the image file.
/// ```text
/// curl -i -X PUT http://127.0.0.1:8080/api/profiles -F "descript=descript2" -F "avatarfile=@image.jpg"
/// ```
///
/// Return the profile with updated data (`UserProfileDto`) with status 200 or 204 (no content) if the profile is not found.
///
#[utoipa::path(
    put,
    path = "/api/profiles",
    request_body(
        content = ModifyUserProfileForm,
        content_type = "multipart/form-data",
        description = "Update profile data.",
        encoding(( "settings" = (content_type = "application/json" )))
    ),
    responses(
        (status = 200, description = "Update the current user profile with new data.", body = UserProfileDto,
        examples(
            ("with_avatar" = (summary = "with an avatar", description = "User profile with avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(1, "Emma_Johnson", "Emma_Johnson@gmail.us", UserRole::User, Some("/avatar/1234151234.png"),
                    Some("Description Emma_Johnson"), Some(PROFILE_THEME_LIGHT_DEF), Some(PROFILE_LOCALE_DEF), Some(json!({"param1": 1}))))
            ))),
            ("without_avatar" = (summary = "without avatar", description = "User profile without avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(2, "James_Miller", "James_Miller@gmail.us", UserRole::User, None, None, Some(PROFILE_THEME_DARK),
                    Some(PROFILE_LOCALE_DEF), Some(json!({"param2": 2}))))
            )))),
        ),
        (status = 204, description = "The current user's profile was not found."),
        (status = 409, description = "Error: nickname (email) is already in use.", body = ApiError, examples(
            ("Nickname" = (summary = "Nickname already used",
                description = "The nickname value has already been used.",
                value = json!(ApiError::new(409, err::MSG_NICKNAME_ALREADY_USE)))),
            ("Email" = (summary = "Email already used",
                description = "The email value has already been used.",
                value = json!(ApiError::new(409, err::MSG_EMAIL_ALREADY_USE))))
        )),
        (status = 413, description = "The file is too large. `curl -i -X PUT http://127.0.0.1:8080/api/profiles
            -F 'avatarfile=@image.jpg'`", body = ApiError,
            example = json!(ApiError::new(413, err::MSG_FILE_TOO_LARGE).add_param(Cow::Borrowed("invalidFileSize"),
                &json!({ "maxFileSize": 160 })))),
        (status = 415, description = "Uploading a file with an invalid type `svg`. `curl -i -X PUT http://127.0.0.1:8080/api/profiles
            -F 'avatarfile=@image.svg'`", body = ApiError,
            example = json!(ApiError::new(415, err::MSG_INVALID_FILE_TYPE).add_param(Cow::Borrowed("invalidFileType"),
                &json!({ "actualFileType": "image/svg+xml", "validFileType": "image/jpeg,image/png" })))),
        (status = 417, description = "Validation error. `curl -X PUT http://127.0.0.1:8080/api/profiles
            -F 'descript=Description' -F 'theme=light' -F 'avatarfile=@image.png'`", body = [ApiError],
            example = json!(ApiError::validations(
                (ModifyUserProfileDto { nickname: None, email: None, role: None, descript: Some("d".to_string()),
                    theme: Some("light".to_string()), locale: None, settings: None }).validate().err().unwrap()
            ) )),
        (status = 500, description = "Error loading file.", body = ApiError, example = json!(
            ApiError::create(500, err::MSG_ERROR_UPLOAD_FILE, "/tmp/demo.jpg - File not found."))),
        (status = 507, description = "Database error.", body = ApiError,
            example = json!(ApiError::create(507, err::MSG_DATABASE, "Error while querying the database."))),
        (status = 510, description = "Error while converting file.", body = ApiError,
            example = json!(ApiError::create(510, err::MSG_ERROR_CONVERT_FILE, "Invalid source file image type \"svg\""))),
    ),
    security(("bearer_auth" = [])),
)]
// PUT /api/profiles
pub async fn put_profile(
    authenticated: Authenticated,
    config_prfl: web::Data<ConfigPrfl>,
    profile_db: web::Data<ProfileDbApp>,
    user_db: web::Data<UserDbApp>,
    user_registr_db: web::Data<UserRegistrDbApp>,
    MultipartForm(modify_user_profile_form): MultipartForm<ModifyUserProfileForm>,
) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };

    // Get the current user's profile.
    let user = authenticated.deref();
    let curr_user_id = user.id;

    // Get data from MultipartForm.
    let modify_user_profile_dto = ModifyUserProfileDto {
        nickname: modify_user_profile_form.nickname.map(|v| v.into_inner()),
        email: modify_user_profile_form.email.map(|v| v.into_inner()),
        role: modify_user_profile_form.role.map(|v| v.into_inner()),
        descript: modify_user_profile_form.descript.map(|v| v.into_inner()),
        theme: modify_user_profile_form.theme.map(|v| v.into_inner()),
        locale: modify_user_profile_form.locale.map(|v| v.into_inner()),
        settings: modify_user_profile_form.settings.map(|v| v.into_inner()),
    };
    let avatar_file = modify_user_profile_form.avatarfile;
    // If there is not a single field in the MultipartForm, it gives an error 400 "Multipart stream is incomplete".

    // Checking the validity of the data model.
    let validation_res = modify_user_profile_dto.validate();

    if let Err(validation_errors) = validation_res {
        let mut is_no_fields_to_update = false;
        #[rustfmt::skip]
        let errors = validation_errors.iter()
            .map(|err| {
                if !is_no_fields_to_update && err.params.contains_key(validators::NM_NO_FIELDS_TO_UPDATE) {
                    is_no_fields_to_update = true;
                    let valid_names = [ModifyUserProfileDto::valid_names(), vec!["avatarfile"]].concat().join(",");
                    ValidationChecks::no_fields_to_update(&[false], &valid_names, err::MSG_NO_FIELDS_TO_UPDATE).err().unwrap()
                } else {
                    err.clone()
                }
            })
            .collect();
        if !is_no_fields_to_update || avatar_file.is_none() {
            error!("{}.{}", 417, msg_validation(&errors));
            return Ok(ApiError::to_response(&ApiError::validations(errors))); // 417
        }
    }

    let nickname = modify_user_profile_dto.nickname.clone().unwrap_or("".to_owned());
    let email = modify_user_profile_dto.email.clone().unwrap_or("".to_owned());
    let nickname2 = nickname.clone();
    let email2 = email.clone();

    if nickname.len() > 0 || email.len() > 0 {
        let mut opt_search: Option<(bool, bool)> = None;

        // Search for "nickname" or "email" in the "users" table.
        let opt_user = user_db
            .find_user_by_nickname_or_email(Some(&nickname2), Some(&email2), false)
            .await
            .map_err(|e| {
                error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
                ApiError::create(507, err::MSG_DATABASE, &e) // 507
            })?;

        // If such an entry exists in the "users" table, then exit.
        if let Some(user) = opt_user {
            opt_search = Some((nickname2 == user.nickname, email2 == user.email));
        }

        if opt_search.is_none() {
            let opt_user_registr = user_registr_db
                .find_user_registr_by_nickname_or_email(Some(&nickname), Some(&email))
                .await
                .map_err(|e| {
                    error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
                    ApiError::create(507, err::MSG_DATABASE, &e) // 507
                })?;
            // If such an entry exists in the "user_registrs" table, then exit.
            if let Some(user_registr) = opt_user_registr {
                opt_search = Some((nickname == user_registr.nickname, email == user_registr.email));
            }
        }

        // Since the specified "nickname" or "email" is not unique, return an error.
        if let Some((is_nickname, _)) = opt_search {
            #[rustfmt::skip]
            let message = if is_nickname { err::MSG_NICKNAME_ALREADY_USE } else { err::MSG_EMAIL_ALREADY_USE };
            error!("{}.{}", 409, &message);
            return Err(ApiError::new(409, &message)); // 409
        }
    }

    let mut avatar: Option<Option<String>> = None;
    let config_prfl = config_prfl.get_ref().clone();
    let mut path_new_avatar_file = "".to_string();

    while let Some(temp_file) = avatar_file {
        // Delete the old version of the avatar file.
        if temp_file.size == 0 {
            avatar = Some(None); // Set the "avatar" field to `NULL`.
            break;
        }

        // Checking the mime type file for valid mime types.
        #[rustfmt::skip]
        let file_mime_type = match temp_file.content_type { Some(v) => v.to_string(), None => "".to_string() };
        let valid_file_mime_types: Vec<String> = config_prfl.prfl_avatar_valid_types.clone();
        if !valid_file_mime_types.contains(&file_mime_type) {
            let json = json!({ "actualFileType": &file_mime_type, "validFileType": &valid_file_mime_types.join(",") });
            #[rustfmt::skip]
            error!("{}.{}; {}", 415, err::MSG_INVALID_FILE_TYPE, json.to_string());
            return Err(ApiError::new(415, err::MSG_INVALID_FILE_TYPE) // 415
                .add_param(Cow::Borrowed("invalidFileType"), &json));
        }

        // Get the file stem and extension for the new file.
        #[rustfmt::skip]
        let name = format!("{}.{}", get_file_name(curr_user_id, Utc::now()), file_mime_type.replace(&format!("{}/", IMAGE), ""));
        // Add 'file path' + 'file name'.'file extension'.
        let path: path::PathBuf = [&config_prfl.prfl_avatar_files_dir, &name].iter().collect();
        let full_path_file = path.to_str().unwrap().to_string();
        // Copy the uploaded file to the directory specified in the configuration.
        // Note: if a file exists at the target path, fs::copy() will atomically replace it.
        #[rustfmt::skip]
        fs::copy(temp_file.file.path(), &full_path_file).map_err(|err| {
            let msg = format!("{} - {}", &full_path_file, err.to_string());
            error!("{}.{}; {}", 500, err::MSG_ERROR_UPLOAD_FILE, &msg);
            ApiError::create(500, err::MSG_ERROR_UPLOAD_FILE, &msg) // 500
        })?;
        path_new_avatar_file = full_path_file;

        // Convert the file to another mime type.
        let res_convert_img_file = convert_avatar_file(&path_new_avatar_file, config_prfl.clone(), "put_profile()").map_err(|e| {
            error!("{}.{}; {}", 510, err::MSG_ERROR_CONVERT_FILE, &e);
            ApiError::create(510, err::MSG_ERROR_CONVERT_FILE, &e) // 510
        })?;
        if let Some(new_path_file) = res_convert_img_file {
            path_new_avatar_file = new_path_file;
        }

        break;
    }

    let alias_path_prfl = alias_path_profile::AliasPrfl::new(&config_prfl.prfl_avatar_files_dir);
    let alias_prfl = alias_path_prfl.as_ref();

    if path_new_avatar_file.len() > 0 {
        // Replace file path prefix with alias.
        let alias_avatar_file = alias_prfl.path_to_alias(&path_new_avatar_file);
        avatar = Some(Some(alias_avatar_file));
    }

    let mut modify_user_profile: ModifyUserProfile = modify_user_profile_dto.into();
    modify_user_profile.avatar = avatar;

    let mut path_old_avatar_file: String = "".to_owned();

    if modify_user_profile.avatar.is_some() {
        // Get the current value of the 'avatar' field.
        let opt_curr_profile = profile_db.get_profile_by_id(curr_user_id).await.map_err(|e| {
            error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
            ApiError::create(507, err::MSG_DATABASE, &e) // 507
        })?;

        if let Some(curr_profile) = opt_curr_profile {
            path_old_avatar_file = curr_profile.avatar.unwrap_or("".to_string());
        }
    }

    // Modify an entity (profile).
    let res_user_profile = profile_db.modify_user_profile(curr_user_id, modify_user_profile).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    });

    let opt_user_profile = res_user_profile.map_err(|err| {
        if path_new_avatar_file.len() > 0 {
            if let Err(err) = fs::remove_file(&path_new_avatar_file) {
                error!("put_profile() remove_file({}): error: {:?}", &path_new_avatar_file, err);
            }
        }
        err
    })?;

    if opt_user_profile.is_some() {
        // If the file path starts with alice, then the file corresponds to the entity type.
        // And only then can the file be deleted.
        if alias_prfl.starts_with_alias(&path_old_avatar_file) {
            // Return file path prefix instead of alias.
            let full_path_file_img = alias_prfl.alias_to_path(&path_old_avatar_file);
            if let Err(err) = fs::remove_file(&full_path_file_img) {
                error!("put_profile() remove_file({}): error: {:?}", &full_path_file_img, err);
            }
        }
    } else {
        if path_new_avatar_file.len() > 0 {
            if let Err(err) = fs::remove_file(&path_new_avatar_file) {
                error!("put_profile() remove_file({}): error: {:?}", &path_new_avatar_file, err);
            }
        }
    }

    if let Some(timer) = timer {
        info!("put_profile() time: {}", format!("{:.2?}", timer.elapsed()));
    }
    if let Some(user_profile) = opt_user_profile {
        let user_profile_dto = UserProfileDto::from(user_profile);
        Ok(HttpResponse::Ok().json(user_profile_dto)) // 200
    } else {
        Ok(HttpResponse::NoContent().finish()) // 204
    }
}

// ** Section: put_profile_new_password **

/// put_profile_new_password
///
/// Update the password of the current user (`UserProfileDto`).
///
/// Request structure:
/// ```text
/// {
///   password: String,      // required
///   new_password: String,  // required
/// }
/// ```
/// Where:
/// "password" - current password value;
/// "new_password" - value of the new password;
///
/// One could call with following curl.
/// ```text
/// curl -i -X PUT http://127.0.0.1:8080/api/profiles_new_password  \
/// -d {"password": "Pass_123", "new_password": "Pass#3*0"} \
/// -H 'Content-Type: application/json'
/// ```
///
/// Return the current user (`UserProfileDto`) with status 200 or 204 (no content) if the user is not found.
///
#[utoipa::path(
    request_body(
        content = NewPasswordUserProfileDto,
        description = "Update the password of the current user.",
    ),
    responses(
        (status = 200, description = "Data about the current user.", body = UserProfileDto,
            examples(
            ("with_avatar" = (summary = "with an avatar", description = "User profile with avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(1, "Emma_Johnson", "Emma_Johnson@gmail.us", UserRole::User, Some("/avatar/1234151234.png"),
                    Some("Description Emma_Johnson"), Some(PROFILE_THEME_LIGHT_DEF), Some(PROFILE_LOCALE_DEF), None))
            ))),
            ("without_avatar" = (summary = "without avatar", description = "User profile without avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(2, "James_Miller", "James_Miller@gmail.us", UserRole::User, None, None, Some(PROFILE_THEME_DARK),
                Some(PROFILE_LOCALE_DEF), None))
            )))),
        ),
        (status = 204, description = "The current user was not found."),
        (status = 401, description = "The nickname or password is incorrect or the token is missing.", body = ApiError,
            example = json!(ApiError::new(401, err::MSG_PASSWORD_INCORRECT))),
        (status = 409, description = "Error when comparing password hashes.", body = ApiError,
            example = json!(ApiError::create(409, err::MSG_INVALID_HASH, "Parameter is empty."))),
        (status = 417, body = [ApiError],
            description = "Validation error. `curl -i -X PUT http://127.0.0.1:8080/api/profiles_new_password \
            -d '{\"password\": \"pas\", \"new_password\": \"word\"}'`",
            example = json!(ApiError::validations(
                (NewPasswordUserProfileDto {password: "pas".to_string(), new_password: "word".to_string()}).validate().err().unwrap()) )),
        (status = 500, description = "Error while calculating the password hash.", body = ApiError,
            example = json!(ApiError::create(500, err::MSG_ERROR_HASHING_PASSWORD, "Parameter is empty."))),
        (status = 507, description = "Database error.", body = ApiError,
            example = json!(ApiError::create(507, err::MSG_DATABASE, "Error while querying the database."))),
    ),
    security(("bearer_auth" = []))
)]
// PUT /api/profiles_new_password
#[put("/api/profiles_new_password", wrap = "RequireAuth::allowed_roles(RequireAuth::all_roles())")]
pub async fn put_profile_new_password(
    authenticated: Authenticated,
    user_db: web::Data<UserDbApp>,
    profile_db: web::Data<ProfileDbApp>,
    json_body: web::Json<NewPasswordUserProfileDto>,
) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };

    let user = authenticated.deref();
    let user_id = user.id;

    // Checking the validity of the data model.
    let validation_res = json_body.validate();
    if let Err(validation_errors) = validation_res {
        error!("{}.{}", 417, msg_validation(&validation_errors));
        return Ok(ApiError::to_response(&ApiError::validations(validation_errors))); // 417
    }

    let new_password_user_profile: NewPasswordUserProfileDto = json_body.into_inner();
    let new_password = new_password_user_profile.new_password.clone();

    // Get a hash of the new password.
    let new_password_hashed = hash_tools::encode_hash(&new_password).map_err(|e| {
        error!("{}.{}; {}", 500, err::MSG_ERROR_HASHING_PASSWORD, &e.to_string());
        ApiError::create(500, err::MSG_ERROR_HASHING_PASSWORD, &e.to_string()) // 500
    })?;

    // Find user by id.
    let opt_user_pwd = user_db.get_user_by_id(user_id, true).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    let user_pwd = opt_user_pwd.ok_or_else(|| {
        error!("{}.{}", 401, err::MSG_WRONG_NICKNAME_EMAIL);
        ApiError::new(401, err::MSG_WRONG_NICKNAME_EMAIL) // 401 (A)
    })?;

    // Get the value of the old password.
    let curr_password = new_password_user_profile.password.clone();
    // Get a hash of the old password.
    let curr_password_hashed = user_pwd.password.to_string();

    // Check whether the hash for the specified password value matches the old password hash.
    let password_matches = hash_tools::compare_hash(&curr_password, &curr_password_hashed).map_err(|e| {
        error!("{}.{}; {}", 409, err::MSG_INVALID_HASH, &e);
        ApiError::create(409, err::MSG_INVALID_HASH, &e) // 409
    })?;

    // If the hash for the specified password does not match the old password hash, then return an error.
    if !password_matches {
        error!("{}.{}", 401, err::MSG_PASSWORD_INCORRECT);
        return Err(ApiError::new(401, err::MSG_PASSWORD_INCORRECT)); // 401 (B)
    }

    // Set a new user password.

    // Create a model to update the "password" field in the user profile.
    let modify_user_profile = ModifyUserProfile {
        nickname: None,
        email: None,
        password: Some(new_password_hashed),
        role: None,
        avatar: None,
        descript: None,
        theme: None,
        locale: None,
        settings: None,
    };
    // Update the password hash for the user profile.
    let opt_user_profile = profile_db.modify_user_profile(user_id, modify_user_profile).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    if let Some(timer) = timer {
        info!("put_profile_new_password() time: {}", format!("{:.2?}", timer.elapsed()));
    }
    // If the user profile was updated successfully, return the user profile.
    if let Some(user_profile) = opt_user_profile {
        let user_profile_dto = UserProfileDto::from(user_profile);
        Ok(HttpResponse::Ok().json(user_profile_dto)) // 200
    } else {
        // Otherwise, return empty content.
        Ok(HttpResponse::NoContent().finish()) // 204
    }
}

// ** Section: delete_profile **

/// delete_profile
///
/// Delete a user profile for the specified ID.
///
/// One could call with following curl.
/// ```text
/// curl -i -X DELETE http://127.0.0.1:8080/api/profiles/1
/// ```
///
/// Return the deleted user's profile (`UserProfileDto`) with status 200 or 204 (no content) if the user's profile is not found.
/// This will delete the user's image file. All user streams are also deleted, including stream logo files.
///
#[utoipa::path(
    responses(
        (status = 200, description = "The specified user profile was deleted successfully.", body = UserProfileDto,
            examples(
            ("with_avatar" = (summary = "with an avatar", description = "User profile with avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(1, "Emma_Johnson", "Emma_Johnson@gmail.us", UserRole::User, Some("/avatar/1234151234.png"),
                    Some("Description Emma_Johnson"), Some(PROFILE_THEME_LIGHT_DEF), Some(PROFILE_LOCALE_DEF), None))
            ))),
            ("without_avatar" = (summary = "without avatar", description = "User profile without avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(2, "James_Miller", "James_Miller@gmail.us", UserRole::User, None, None, Some(PROFILE_THEME_DARK),
                    Some(PROFILE_LOCALE_DEF), None))
            )))),
        ),
        (status = 204, description = "The specified user profile was not found."),
        (status = 401, description = "An authorization token is required.", body = ApiError,
            example = json!(ApiError::new(401, err::MSG_MISSING_TOKEN))),
        (status = 403, description = "Access denied: insufficient user rights.", body = ApiError,
            example = json!(ApiError::new(403, err::MSG_ACCESS_DENIED))),
        (status = 404, description = "Error parsing input parameter. `curl -i -X DELETE http://127.0.0.1:8080/api/profiles/2a`",
            body = ApiError, example = json!(ApiError::new(404, "can not parse \"2a\" to a u32"))),
        (status = 507, description = "Database error.", body = ApiError,
            example = json!(ApiError::create(507, err::MSG_DATABASE, "Error while querying the database."))),
    ),
    params(("id", description = "Unique user ID.")),
    security(("bearer_auth" = [])),
)]
// DELETE /api/profiles/{id}
#[delete("/api/profiles/{id}", wrap = "RequireAuth::allowed_roles(RequireAuth::admin_role())")]
pub async fn delete_profile(
    config_prfl: web::Data<config_prfl::ConfigPrfl>,
    user_db: web::Data<UserDbApp>,
    profile_db: web::Data<ProfileDbApp>,
    user_id: web::Path<u32>,
) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };

    // Get data from request.
    let user_id: i32 = user_id.into_inner().try_into().unwrap();

    // Get profile information and a list of logo file names for user streams.
    // Get the value of an entity (profile) by user ID.
    let opt_profile = profile_db.get_profile_by_id(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    // Filter for the list of stream logos by user ID.
    let path_stream_log_files = profile_db.filter_stream_logos(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    // Get the path to the "avatar" file.
    let mut path_avatar_file = "".to_string();
    if let Some(profile) = opt_profile.clone() {
        path_avatar_file = profile.avatar.clone().unwrap_or("".to_string());
    }

    // Delete an entity (profile).
    let opt_user = user_db.delete_user(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    let mut opt_user_profile_dto: Option<UserProfileDto> = None;

    if let Some(user) = opt_user {
        let user_profile = UserProfile::from(user);
        let mut user_profile_dto = UserProfileDto::from(user_profile);
        if let Some(profile) = opt_profile {
            user_profile_dto.update_profile(profile);
        }
        opt_user_profile_dto = Some(user_profile_dto);

        let config_prfl = config_prfl.get_ref().clone();
        let alias_path_prfl = alias_path_profile::AliasPrfl::new(&config_prfl.prfl_avatar_files_dir);
        let alias_prfl = alias_path_prfl.as_ref();

        // If the file path starts with alice, then the file corresponds to the entity type.
        // And only then can the file be deleted.
        if alias_prfl.starts_with_alias(&path_avatar_file) {
            // Return file path prefix instead of alias.
            let full_path_avatar_file = alias_prfl.alias_to_path(&path_avatar_file);
            if let Err(err) = fs::remove_file(&full_path_avatar_file) {
                error!("delete_profile() remove_file({}): error: {:?}", &full_path_avatar_file, err);
            }
        }
        // Delete all specified logo files in the given list.
        let _ = remove_stream_logo_files1(&path_stream_log_files, &get_logo_files_dir());
    }

    if let Some(timer) = timer {
        info!("delete_profile() time: {}", format!("{:.2?}", timer.elapsed()));
    }
    if let Some(user_profile_dto) = opt_user_profile_dto {
        Ok(HttpResponse::Ok().json(user_profile_dto)) // 200
    } else {
        Ok(HttpResponse::NoContent().finish()) // 204
    }
}

// ** Section: delete_profile_current **

/// delete_profile_current
///
/// Delete the current user's profile.
///
/// One could call with following curl.
/// ```text
/// curl -i -X DELETE http://127.0.0.1:8080/api/profiles_current
/// ```
///
/// Return the deleted current user's profile (`UserProfileDto`) with status 200 or 204 (no content) if the current user's profile is not found.
/// This will delete the user's image file. All user streams are also deleted, including stream logo files.
///
#[utoipa::path(
    responses(
        (status = 200, description = "The current user's profile has been successfully deleted.", body = UserProfileDto,
            examples(
            ("with_avatar" = (summary = "with an avatar", description = "User profile with avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(1, "Emma_Johnson", "Emma_Johnson@gmail.us", UserRole::User, Some("/avatar/1234151234.png"),
                    Some("Description Emma_Johnson"), Some(PROFILE_THEME_LIGHT_DEF), Some(PROFILE_LOCALE_DEF), None))
            ))),
            ("without_avatar" = (summary = "without avatar", description = "User profile without avatar.",
                value = json!(UserProfileDto::from(
                UserProfile::new(2, "James_Miller", "James_Miller@gmail.us", UserRole::User, None, None, Some(PROFILE_THEME_DARK),
                    Some(PROFILE_LOCALE_DEF), None))
            )))),
        ),
        (status = 204, description = "The current user's profile was not found."),
        (status = 401, description = "An authorization token is required.", body = ApiError,
            example = json!(ApiError::new(401, err::MSG_MISSING_TOKEN))),
        (status = 507, description = "Database error.", body = ApiError,
            example = json!(ApiError::create(507, err::MSG_DATABASE, "Error while querying the database."))),
    ),
    security(("bearer_auth" = [])),
)]
// DELETE /api/profiles_current
#[delete("/api/profiles_current", wrap = "RequireAuth::allowed_roles(RequireAuth::all_roles())")]
pub async fn delete_profile_current(
    authenticated: Authenticated,
    config_prfl: web::Data<config_prfl::ConfigPrfl>,
    user_db: web::Data<UserDbApp>,
    profile_db: web::Data<ProfileDbApp>,
) -> actix_web::Result<HttpResponse, ApiError> {
    let timer = if log_enabled!(Info) { Some(tm::now()) } else { None };

    // Get current user details.
    let user = authenticated.deref();
    let user_id = user.id;

    // Get profile information and a list of logo file names for user streams.

    // Get the value of an entity (profile) by user ID.
    let opt_profile = profile_db.get_profile_by_id(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    // Filter for the list of stream logos by user ID.
    let path_stream_log_files = profile_db.filter_stream_logos(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    // Get the path to the "avatar" file.
    let mut path_avatar_file = "".to_string();
    if let Some(profile) = opt_profile.clone() {
        path_avatar_file = profile.avatar.clone().unwrap_or("".to_string());
    }

    // Delete an entity (profile).
    let opt_user = user_db.delete_user(user_id).await.map_err(|e| {
        error!("{}.{}; {}", 507, err::MSG_DATABASE, &e);
        ApiError::create(507, err::MSG_DATABASE, &e) // 507
    })?;

    let mut opt_user_profile_dto: Option<UserProfileDto> = None;

    if let Some(user) = opt_user {
        let user_profile = UserProfile::from(user);
        let mut user_profile_dto = UserProfileDto::from(user_profile);
        if let Some(profile) = opt_profile {
            user_profile_dto.update_profile(profile);
        }
        opt_user_profile_dto = Some(user_profile_dto);

        let config_prfl = config_prfl.get_ref().clone();
        let alias_path_prfl = alias_path_profile::AliasPrfl::new(&config_prfl.prfl_avatar_files_dir);
        let alias_prfl = alias_path_prfl.as_ref();

        // If the file path starts with alice, then the file corresponds to the entity type.
        // And only then can the file be deleted.
        if alias_prfl.starts_with_alias(&path_avatar_file) {
            // Return file path prefix instead of alias.
            let full_path_avatar_file = alias_prfl.alias_to_path(&path_avatar_file);
            if let Err(err) = fs::remove_file(&full_path_avatar_file) {
                error!("delete_profile_current() remove_file({}): error: {:?}", &full_path_avatar_file, err);
            }
        }
        // Delete all specified logo files in the given list.
        let _ = remove_stream_logo_files1(&path_stream_log_files, &get_logo_files_dir());
    }

    if let Some(timer) = timer {
        info!("delete_profile_current() time: {}", format!("{:.2?}", timer.elapsed()));
    }
    if let Some(user_profile_dto) = opt_user_profile_dto {
        Ok(HttpResponse::Ok().json(user_profile_dto)) // 200
    } else {
        Ok(HttpResponse::NoContent().finish()) // 204
    }
}

#[cfg(all(test, feature = "mockdata"))]
pub mod tests {

    use actix_web::{
        http,
        web::{Data, ServiceConfig},
    };
    use vrb_common::api_error::ApiError;
    use vrb_tools::{config_app, token_data::BEARER};

    pub fn header_auth(token: &str) -> (http::header::HeaderName, http::header::HeaderValue) {
        let header_value = http::header::HeaderValue::from_str(&format!("{}{}", BEARER, token)).unwrap();
        (http::header::AUTHORIZATION, header_value)
    }

    pub fn cfg_config_app(config_app: config_app::ConfigApp) -> impl FnOnce(&mut ServiceConfig) {
        move |config: &mut ServiceConfig| {
            config.app_data(Data::new(config_app));
        }
    }

    pub fn check_app_err(app_err_vec: Vec<ApiError>, status: u16, msgs: &[&str]) {
        assert_eq!(app_err_vec.len(), msgs.len());
        for (idx, msg) in msgs.iter().enumerate() {
            let app_err = app_err_vec.get(idx).unwrap();
            assert_eq!(app_err.status, status);
            assert_eq!(app_err.message, msg.to_string());
        }
    }
}
