#[cfg(all(test, feature = "mockdata"))]
pub mod tests {
    use std::{
        fs,
        path::{self, Path},
    };

    use actix_web::{
        App, body, dev,
        http::StatusCode,
        http::header::{CONTENT_TYPE, HeaderValue},
        test,
    };
    use serde_json;
    use vrb_authent::{
        config_jwt,
        user_db::tests::{ADMIN, USER, USER1_ID, UserDbTest},
        user_models::Session,
    };
    use vrb_tools::png_files;

    use crate::{
        config_prfl::{self, ALIAS_AVATAR_FILES_DIR},
        profile_controller::{ProfileDelete, delete_profile, delete_profile_current, tests as ProfileCtrlTest},
        profile_db::tests::{ALIAS_LOGO_FILES_DIR1, ProfileDbTest},
        profile_models::UserProfileDto,
    };

    const MSG_FAILED_DESER: &str = "Failed to deserialize response from JSON.";

    fn prefix_replace2(file: impl AsRef<Path>, alias: impl AsRef<Path>, direct: impl AsRef<Path>) -> String {
        let file = file.as_ref();
        let result = if file.starts_with(&alias) {
            direct.as_ref().join(file.strip_prefix(&alias).unwrap())
        } else {
            file.to_path_buf()
        };
        result.display().to_string()
    }

    // ** delete_profile **

    #[actix_web::test]
    async fn test_delete_profile_invalid_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let profile_id_bad = format!("{}a", data_u.0.get(0).unwrap().id);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/profiles/{}", profile_id_bad))
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND); // 404
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert_eq!(body_str, format!("can not parse \"{}\" to a u32", profile_id_bad));
    }
    #[actix_web::test]
    async fn test_delete_profile_non_existent_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let user_id = data_u.0.get(0).unwrap().id;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/profiles/{}", user_id + 1))
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT); // 204
    }
    #[actix_web::test]
    async fn test_delete_profile_existent_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get(0).unwrap().clone();
        let profile1_id = profile1.user_id;
        let user_profile1_dto = UserProfileDto::from(profile1);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/profiles/{}", profile1_id))
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(user_profile1_dto).to_string();
        let profile_dto_org: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile_dto_org);
    }
    #[actix_web::test]
    async fn test_delete_profile_with_img() {
        let config_prfl = config_prfl::get_test_config();
        let prfl_avatar_files_dir = config_prfl.prfl_avatar_files_dir; // "./tmp"
        let name_file = "test_delete_profile_with_img.png";
        let path_name_file = format!("{}/{}", &prfl_avatar_files_dir, name_file);
        png_files::save_buf_png(&path_name_file, png_files::get_buf_png(1)).unwrap();
        let path_name_alias = format!("{}/{}", ALIAS_AVATAR_FILES_DIR, name_file);
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let mut profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get_mut(0).unwrap();
        profile1.avatar = Some(path_name_alias);
        let profile1_id = profile1.user_id;
        let profile_dto = UserProfileDto::from(profile1.clone());
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/profiles/{}", profile1_id))
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name_file).exists();
        let _ = fs::remove_file(&path_name_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(!is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(profile_dto).to_string();
        let profile_dto_org: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile_dto_org);
    }
    #[actix_web::test]
    async fn test_delete_profile_with_img_not_alias() {
        let config_prfl = config_prfl::get_test_config();
        let prfl_avatar_files_dir = config_prfl.prfl_avatar_files_dir; // "./tmp"
        let name_file = "test_delete_profile_with_img_not_alias.png";
        let path_name_file = format!("{}/{}", &prfl_avatar_files_dir, name_file);
        png_files::save_buf_png(&path_name_file, png_files::get_buf_png(1)).unwrap();
        let path_name_alias = format!("/1{}/{}", ALIAS_AVATAR_FILES_DIR, name_file);
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let mut profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get_mut(0).unwrap();
        profile1.avatar = Some(path_name_alias);
        let profile1_id = profile1.user_id;
        let profile_dto = UserProfileDto::from(profile1.clone());
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/profiles/{}", profile1_id))
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name_file).exists();
        let _ = fs::remove_file(&path_name_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(profile_dto).to_string();
        let profile_dto_org: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile_dto_org);
    }
    #[actix_web::test]
    async fn test_delete_profile_with_stream_img() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let profile_dto = UserProfileDto::from(profiles.get(0).unwrap().clone());
        let profile1_id = profile_dto.id;
        let config_prfl = config_prfl::get_test_config();
        let alias_logo_file = ProfileDbTest::stream_logo_file(profile1_id);
        let path_logo_file = prefix_replace2(&alias_logo_file, ALIAS_LOGO_FILES_DIR1, &config_prfl.prfl_avatar_files_dir);
        // Create a logo file for this user's stream.
        png_files::save_buf_png(&path_logo_file, png_files::get_buf_png(1)).unwrap();
        let files_dir = config_prfl.prfl_avatar_files_dir.clone();
        // Create the file deletion function by the specified path of the alias file.
        let profile_delete_fn = Box::new(move |file_items: &[String]| {
            let mut result: usize = 0;
            for alias_logo in file_items {
                let path_logo = prefix_replace2(alias_logo, ALIAS_LOGO_FILES_DIR1, &files_dir);
                result += if fs::remove_file(&path_logo).is_ok() { 1 } else { 0 };
            }
            result
        });
        let profile_delete = ProfileDelete { action: profile_delete_fn };
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl))
                .configure(ProfileCtrlTest::cfg_profile_delete(profile_delete))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/profiles/{}", profile1_id))
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_logo_file).exists();
        let _ = fs::remove_file(&path_logo_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        // By default, the stream logo-file remains. It should be removed separately.
        // Closing "profile_delete_fn" should delete the logo-file.
        assert!(!is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(profile_dto).to_string();
        let profile_dto_org: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile_dto_org);
    }

    // ** delete_profile_current **

    #[actix_web::test]
    async fn test_delete_profile_current_without_img() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get(0).unwrap().clone();
        let profile1_dto = UserProfileDto::from(profile1);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile_current)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri("/api/profiles_current")
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(profile1_dto).to_string();
        let profile1_dto_ser: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile1_dto_ser);
    }
    #[actix_web::test]
    async fn test_delete_profile_current_with_img() {
        let config_prfl = config_prfl::get_test_config();
        let prfl_avatar_files_dir = config_prfl.prfl_avatar_files_dir; // "./tmp"
        let name_file = "test_delete_profile_current_with_img.png";
        let path_name_file = format!("{}/{}", &prfl_avatar_files_dir, name_file);
        png_files::save_buf_png(&path_name_file, png_files::get_buf_png(1)).unwrap();
        let path_name_alias = format!("{}/{}", ALIAS_AVATAR_FILES_DIR, name_file);
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let mut profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get_mut(0).unwrap();
        profile1.avatar = Some(path_name_alias);
        let profile_dto = UserProfileDto::from(profile1.clone());
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile_current)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri("/api/profiles_current")
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name_file).exists();
        let _ = fs::remove_file(&path_name_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(!is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(profile_dto).to_string();
        let profile_dto_org: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile_dto_org);
    }
    #[actix_web::test]
    async fn test_delete_profile_current_with_img_not_alias() {
        let config_prfl = config_prfl::get_test_config();
        let prfl_avatar_files_dir = config_prfl.prfl_avatar_files_dir; // "./tmp"
        let name_file = "test_delete_profile_current_with_img_not_alias.png";
        let path_name_file = format!("{}/{}", &prfl_avatar_files_dir, name_file);
        png_files::save_buf_png(&path_name_file, png_files::get_buf_png(1)).unwrap();
        let path_name_alias = format!("/1{}/{}", ALIAS_AVATAR_FILES_DIR, name_file);
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN]);
        let mut profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get_mut(0).unwrap();
        profile1.avatar = Some(path_name_alias);
        let profile_dto = UserProfileDto::from(profile1.clone());
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile_current)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri("/api/profiles_current")
            .insert_header(ProfileCtrlTest::header_auth(&token1)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name_file).exists();
        let _ = fs::remove_file(&path_name_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(profile_dto).to_string();
        let profile_dto_org: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile_dto_org);
    }
    #[actix_web::test]
    async fn test_delete_profile_current_with_stream_img() {
        let data_u = UserDbTest::users(&[USER, ADMIN]);
        let data_u_0 = Vec::from([data_u.0.get(1).unwrap().clone()]);
        let profiles = ProfileDbTest::profiles(&data_u_0);
        let profile_dto = UserProfileDto::from(profiles.get(0).unwrap().clone());
        let profile2_id = profile_dto.id;
        let sessions = vec![Session::new(profile2_id, Some(config_jwt::tests::get_num_token(profile2_id)))];
        let data_u = (data_u_0, sessions);
        let token2 = config_jwt::tests::get_token(profile2_id);
        let config_prfl = config_prfl::get_test_config();
        let alias_logo_file = ProfileDbTest::stream_logo_file(profile2_id);
        let path_logo_file = prefix_replace2(&alias_logo_file, ALIAS_LOGO_FILES_DIR1, &config_prfl.prfl_avatar_files_dir);
        // Create a logo file for this user's stream.
        png_files::save_buf_png(&path_logo_file, png_files::get_buf_png(1)).unwrap();
        let files_dir = config_prfl.prfl_avatar_files_dir.clone();
        // Create the file deletion function by the specified path of the alias file.
        let profile_delete_fn = Box::new(move |file_items: &[String]| {
            let mut result: usize = 0;
            for alias_logo in file_items {
                let path_logo = prefix_replace2(alias_logo, ALIAS_LOGO_FILES_DIR1, &files_dir);
                result += if fs::remove_file(&path_logo).is_ok() { 1 } else { 0 };
            }
            result
        });
        let profile_delete = ProfileDelete { action: profile_delete_fn };
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_profile_current)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl))
                .configure(ProfileCtrlTest::cfg_profile_delete(profile_delete))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri("/api/profiles_current")
            .insert_header(ProfileCtrlTest::header_auth(&token2)).to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_logo_file).exists();
        let _ = fs::remove_file(&path_logo_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        // By default, the stream logo-file remains. It should be removed separately.
        assert!(!is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = serde_json::from_slice(&body).expect(MSG_FAILED_DESER);
        let json = serde_json::json!(profile_dto).to_string();
        let profile_dto_org: UserProfileDto = serde_json::from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(profile_dto_res, profile_dto_org);
    }
}
