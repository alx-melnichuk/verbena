#[cfg(all(test, feature = "mockdata"))]
pub mod tests {
    use std::{borrow::Cow, fs, path};

    use actix_multipart::test::{TestFormField, create_form_data_payload_and_headers_from_fields};
    use actix_web::{
        App, body, dev,
        http::StatusCode,
        http::header::{CONTENT_TYPE, HeaderValue},
        test,
    };
    use chrono::{SecondsFormat, Utc};
    use serde_json::{from_slice, json};
    use vrb_authent::{
        config_jwt,
        user_db::tests::{USER, USER1_ID, UserDbTest},
        user_models,
        user_models::UserMock,
        user_registr_db::tests::UserRegistrDbTest,
    };
    use vrb_common::{api_error::ApiError, consts, err, profile, validators};
    use vrb_db::enm_user_role::UserRole;
    use vrb_tools::{cdis::coding, hash_tools, png_files};

    use crate::{
        config_prfl,
        profile_controller::{
            put_profile, put_profile_new_password,
            tests::{self as ProfileCtrlTest, check_app_err},
        },
        profile_db::tests::ProfileDbTest,
        profile_models::{ModifyUserProfileDto, NewPasswordUserProfileDto, ProfileMock, UserProfile, UserProfileDto},
    };

    const MSG_FAILED_DESER: &str = "Failed to deserialize response from JSON.";
    const MSG_CONTENT_TYPE_ERROR: &str = "Could not find Content-Type header";

    // ** put_profile **

    #[actix_web::test]
    async fn test_put_profile_no_form() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST); // 400
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert!(body_str.contains(MSG_CONTENT_TYPE_ERROR));
    }

    #[actix_web::test]
    async fn test_put_profile_empty_form() {
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err_vec.len(), 1);
        let app_err = app_err_vec.get(0).unwrap();
        assert_eq!(app_err.message, err::MSG_NO_FIELDS_TO_UPDATE);
        let key = Cow::Borrowed(validators::NM_NO_FIELDS_TO_UPDATE);
        #[rustfmt::skip]
        let names1 = app_err.params.get(&key).unwrap().get("validNames").unwrap().as_str().unwrap();
        let names2 = [ModifyUserProfileDto::valid_names(), vec!["avatarfile"]].concat().join(",");
        assert_eq!(names1, &names2);
    }
    #[actix_web::test]
    async fn test_put_profile_form_with_invalid_name() {
        let name_file = "test_put_profile_form_with_invalid_name.png";
        let buf_png = png_files::get_buf_png(2);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile1", buf_png).filename(name_file).content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;

        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err_vec.len(), 1);
        let app_err = app_err_vec.get(0).unwrap();
        assert_eq!(app_err.message, err::MSG_NO_FIELDS_TO_UPDATE);
        let key = Cow::Borrowed(validators::NM_NO_FIELDS_TO_UPDATE);
        #[rustfmt::skip]
        let names1 = app_err.params.get(&key).unwrap().get("validNames").unwrap().as_str().unwrap();
        let names2 = [ModifyUserProfileDto::valid_names(), vec!["avatarfile"]].concat().join(",");
        assert_eq!(names1, &names2);
    }
    #[actix_web::test]
    async fn test_put_profile_field_name_min() {
        let nickname_min = UserMock::nickname_min();
        let email_min = UserMock::email_min();
        let descript_min = ProfileMock::descript_min();
        let theme_min = ProfileMock::theme_min();
        let locale_min = ProfileMock::locale_min();
        let settings_min = ProfileMock::settings_min();

        let exp_err_vec = ApiError::validations(vec![
            user_models::validate_nickname(&nickname_min).err().unwrap(),
            user_models::validate_email(&email_min).err().unwrap(),
            profile::validate_descript(&descript_min).err().unwrap(),
            profile::validate_theme(&theme_min).err().unwrap(),
            profile::validate_locale(&locale_min).err().unwrap(),
            profile::validate_settings(&settings_min.clone()).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("nickname", nickname_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("email", email_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("theme", theme_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("locale", locale_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("settings", settings_min).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(exp_err_vec, app_err_vec);
    }
    #[actix_web::test]
    async fn test_put_profile_field_name_max() {
        let nickname_max = UserMock::nickname_max();
        let email_max = UserMock::email_max();
        let descript_max = ProfileMock::descript_max();
        let theme_max = ProfileMock::theme_max();
        let locale_max = ProfileMock::locale_max();
        let settings_max = ProfileMock::settings_max();

        let exp_err_vec = ApiError::validations(vec![
            user_models::validate_nickname(&nickname_max).err().unwrap(),
            user_models::validate_email(&email_max).err().unwrap(),
            profile::validate_descript(&descript_max).err().unwrap(),
            profile::validate_theme(&theme_max).err().unwrap(),
            profile::validate_locale(&locale_max).err().unwrap(),
            profile::validate_settings(&settings_max.clone()).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("nickname", nickname_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("email", email_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("theme", theme_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("locale", locale_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("settings", settings_max).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(exp_err_vec, app_err_vec);
    }
    #[actix_web::test]
    async fn test_put_profile_field_name_wrong() {
        let nickname_wrong = UserMock::nickname_wrong();
        let email_wrong = UserMock::email_wrong();
        let role_wrong = UserMock::role_wrong();
        let settings_wrong = ProfileMock::settings_wrong();

        let exp_err_vec = ApiError::validations(vec![
            user_models::validate_nickname(&nickname_wrong).err().unwrap(),
            user_models::validate_email(&email_wrong).err().unwrap(),
            user_models::validate_role(&role_wrong).err().unwrap(),
            profile::validate_settings(&settings_wrong.clone()).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("nickname", nickname_wrong).content_type(mime::TEXT_PLAIN),
            TestFormField::new("email", email_wrong).content_type(mime::TEXT_PLAIN),
            TestFormField::new("role", role_wrong).content_type(mime::TEXT_PLAIN),
            TestFormField::new("settings", settings_wrong).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(exp_err_vec, app_err_vec);
    }

    #[actix_web::test]
    async fn test_put_profile_if_nickname_exists_in_users() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let nickname1 = data_u.0.get(0).unwrap().nickname.clone();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("nickname", nickname1).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CONFLICT); // 409
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::CONFLICT.as_u16());
        assert_eq!(app_err.message, err::MSG_NICKNAME_ALREADY_USE);
    }
    #[actix_web::test]
    async fn test_put_profile_if_email_exists_in_users() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let email1 = data_u.0.get(0).unwrap().email.clone();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("email", email1).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(true)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CONFLICT); // 409
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::CONFLICT.as_u16());
        assert_eq!(app_err.message, err::MSG_EMAIL_ALREADY_USE);
    }
    #[actix_web::test]
    async fn test_put_profile_if_nickname_exists_in_registr() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let registr = UserRegistrDbTest::registrs(true);
        let nickname1 = registr.get(0).unwrap().nickname.clone();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("nickname", nickname1).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(registr))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value)).set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CONFLICT); // 409
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::CONFLICT.as_u16());
        assert_eq!(app_err.message, err::MSG_NICKNAME_ALREADY_USE);
    }
    #[actix_web::test]
    async fn test_put_profile_if_email_exists_in_registr() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let registr = UserRegistrDbTest::registrs(true);
        let email1 = registr.get(0).unwrap().email.clone();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("email", email1).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(registr))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CONFLICT); // 409
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::CONFLICT.as_u16());
        assert_eq!(app_err.message, err::MSG_EMAIL_ALREADY_USE);
    }
    #[actix_web::test]
    async fn test_put_profile_invalid_file_size() {
        let name1_file = "test_put_profile_invalid_file_size.png";
        let buf_png = png_files::get_buf_png(2);
        let size = buf_png.len();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile", buf_png).filename(name1_file).content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let mut config_prfl = config_prfl::get_test_config();
        let prfl_avatar_max_size = 160;
        config_prfl.prfl_avatar_max_size = prfl_avatar_max_size;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE); // 413
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::PAYLOAD_TOO_LARGE.as_u16());
        assert_eq!(app_err.message, err::MSG_INVALID_FILE_SIZE);
        #[rustfmt::skip]
        let json = json!({ "actualFileSize": size, "maxFileSize": prfl_avatar_max_size });
        assert_eq!(*app_err.params.get("invalidFileSize").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_put_profile_invalid_file_type() {
        let name1_file = "test_put_profile_invalid_file_size.png";
        let buf_png = png_files::get_buf_png(1);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile", buf_png).filename(name1_file).content_type(mime::IMAGE_BMP),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value)).set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE); // 415
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::UNSUPPORTED_MEDIA_TYPE.as_u16());
        assert_eq!(app_err.message, err::MSG_INVALID_FILE_TYPE);
        #[rustfmt::skip]
        let json = json!({ "actualFileType": "image/bmp", "validFileType": "image/jpeg,image/png" });
        assert_eq!(*app_err.params.get("invalidFileType").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_put_profile_valid_data_without_file() {
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let profile = profiles.get(0).unwrap().clone();
        let nickname_s = format!("{}_a", profile.nickname.clone());
        let email_s = format!("{}_a", profile.email.clone());
        let user_role = UserRole::Admin;
        let descript_s = format!("{}_a", profile.descript.clone().unwrap_or("default".to_string()));
        let theme_s = format!("{}_a", profile.theme.clone().unwrap_or("default".to_string()));
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("nickname", nickname_s.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("email", email_s.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("role", user_role.clone().to_string()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript_s.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("theme", theme_s.clone()).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);

        assert_eq!(profile_dto_res.id, profile.user_id);
        assert_eq!(profile_dto_res.nickname, nickname_s);
        assert_eq!(profile_dto_res.email, email_s);
        assert_eq!(profile_dto_res.role, user_role);
        assert_eq!(profile_dto_res.descript, Some(descript_s));
        assert_eq!(profile_dto_res.theme, Some(theme_s));
        // DateTime.to_rfc3339_opts(SecondsFormat::Millis, true) => "2018-01-26T18:30:09.113Z"
        // DateTime.to_rfc3339_opts(SecondsFormat::Secs, true)   => "2018-01-26T18:30:09Z"
        let old_created_at = profile.created_at.to_rfc3339_opts(SecondsFormat::Secs, true);
        #[rustfmt::skip]
        assert_eq!(profile_dto_res.created_at.to_rfc3339_opts(SecondsFormat::Secs, true), old_created_at);
        let old_updated_at = profile.updated_at.to_rfc3339_opts(SecondsFormat::Secs, true);
        #[rustfmt::skip]
        assert_eq!(profile_dto_res.updated_at.to_rfc3339_opts(SecondsFormat::Secs, true), old_updated_at);
    }
    #[actix_web::test]
    async fn test_put_profile_a_with_old0_new1() {
        let name1_file = "test_put_profile_a_with_old0_new1.png";
        let buf_png = png_files::get_buf_png(1);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile", buf_png).filename(name1_file).content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1_id = profiles.get(0).unwrap().user_id;
        let prfl_avatar_files_dir = config_prfl::get_test_config().prfl_avatar_files_dir.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        let now = Utc::now();
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let profile_dto_res_img = profile_dto_res.avatar.unwrap_or("".to_string());
        let img_name_full_path = profile_dto_res_img.replacen(consts::ALIAS_AVATAR_FILES_DIR, &prfl_avatar_files_dir, 1);
        let is_exists_img_new = path::Path::new(&img_name_full_path).exists();
        let _ = fs::remove_file(&img_name_full_path);
        assert!(profile_dto_res_img.len() > 0);
        assert!(profile_dto_res_img.starts_with(consts::ALIAS_AVATAR_FILES_DIR));
        assert!(is_exists_img_new);

        let path_img = path::PathBuf::from(profile_dto_res_img);
        let file_stem = path_img.file_stem().unwrap().to_str().unwrap().to_string(); // file_stem: "1100_3226061294TF"
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string(); // file_stem_part1: "1100"
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string(); // file_stem_part2: "3226061294TF"
        assert_eq!(file_stem_part1, profile1_id.to_string());
        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = now.format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }
    #[actix_web::test]
    async fn test_put_profile_b_with_old0_new1_convert() {
        let name1_file = "test_put_profile_b_with_old0_new1_convert.png";
        let buf_png = png_files::get_buf_png(3);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile", buf_png).filename(name1_file).content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1_id = profiles.get(0).unwrap().user_id;
        let file_ext = "jpeg".to_string();
        let mut config_prfl = config_prfl::get_test_config();
        config_prfl.prfl_avatar_ext = Some(file_ext.clone());
        config_prfl.prfl_avatar_max_width = 18;
        config_prfl.prfl_avatar_max_height = 18;
        let prfl_avatar_files_dir = config_prfl.prfl_avatar_files_dir.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        let now = Utc::now();
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let profile_dto_res_img = profile_dto_res.avatar.unwrap_or("".to_string());
        let img_name_full_path = profile_dto_res_img.replacen(consts::ALIAS_AVATAR_FILES_DIR, &prfl_avatar_files_dir, 1);
        let path = path::Path::new(&img_name_full_path);
        let receiver_ext = path.extension().map(|s| s.to_str().unwrap().to_string()).unwrap();
        let is_exists_img_new = path.exists();
        let _ = fs::remove_file(&img_name_full_path);
        assert_eq!(file_ext, receiver_ext);
        assert!(profile_dto_res_img.len() > 0);
        assert!(profile_dto_res_img.starts_with(consts::ALIAS_AVATAR_FILES_DIR));
        assert!(is_exists_img_new);

        let path_img = path::PathBuf::from(profile_dto_res_img);
        let file_stem = path_img.file_stem().unwrap().to_str().unwrap().to_string(); // file_stem: "1100_3226061294TF"
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string(); // file_stem_part1: "1100"
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string(); // file_stem_part2: "3226061294TF"
        assert_eq!(file_stem_part1, profile1_id.to_string());
        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = now.format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }
    #[actix_web::test]
    async fn test_put_profile_c_with_old1_new1() {
        let prfl_avatar_files_dir = config_prfl::get_test_config().prfl_avatar_files_dir;

        let name0_file = "test_put_profile_c_with_old1_new1.png";
        let path_name0_file = format!("{}/{}", &prfl_avatar_files_dir, name0_file);
        png_files::save_file_png(&(path_name0_file.clone()), 1).unwrap();
        let path_name0_alias = format!("{}/{}", consts::ALIAS_AVATAR_FILES_DIR, name0_file);

        let name1_file = "test_put_profile_c_with_old1_new1_new.png";
        let buf_png = png_files::get_buf_png(1);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile", buf_png).filename(name1_file).content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let mut profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get_mut(0).unwrap();
        profile1.avatar = Some(path_name0_alias.clone());
        let profile1_id = profile1.user_id;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value)).set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name0_file).exists();
        let _ = fs::remove_file(&path_name0_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(!is_exists_img_old);
        let now = Utc::now();
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let profile_dto_res_img = profile_dto_res.avatar.unwrap_or("".to_string());
        let img_name_full_path = profile_dto_res_img.replacen(consts::ALIAS_AVATAR_FILES_DIR, &prfl_avatar_files_dir, 1);
        let is_exists_img_new = path::Path::new(&img_name_full_path).exists();
        let _ = fs::remove_file(&img_name_full_path);
        assert!(profile_dto_res_img.len() > 0);
        assert!(profile_dto_res_img.starts_with(consts::ALIAS_AVATAR_FILES_DIR));
        assert!(is_exists_img_new);

        let path_img = path::PathBuf::from(profile_dto_res_img);
        let file_stem = path_img.file_stem().unwrap().to_str().unwrap().to_string(); // file_stem: "1100_3226061294TF"
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string(); // file_stem_part1: "1100"
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string(); // file_stem_part2: "3226061294TF"
        assert_eq!(file_stem_part1, profile1_id.to_string());

        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = now.format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }
    #[actix_web::test]
    async fn test_put_profile_d_with_old1_new0() {
        let prfl_avatar_files_dir = config_prfl::get_test_config().prfl_avatar_files_dir;

        let name0_file = "test_put_profile_d_with_old1_new0.png";
        let path_name0_file = format!("{}/{}", &prfl_avatar_files_dir, name0_file);
        png_files::save_file_png(&path_name0_file, 1).unwrap();
        let path_name0_alias = format!("{}/{}", consts::ALIAS_AVATAR_FILES_DIR, name0_file);

        let data_u = UserDbTest::users(&[USER]);
        let mut profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get_mut(0).unwrap();
        profile1.avatar = Some(path_name0_alias.clone());
        let descript_s = format!("{}_a", profile1.descript.clone().unwrap_or("default".to_string()));
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("descript", descript_s.clone()).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name0_file).exists();
        let _ = fs::remove_file(path_name0_file.clone());
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let profile_dto_res_img = profile_dto_res.avatar.unwrap_or("".to_string());
        assert!(profile_dto_res_img.len() > 0);
        assert!(profile_dto_res_img.starts_with(consts::ALIAS_AVATAR_FILES_DIR));
        assert_eq!(&path_name0_alias, &profile_dto_res_img);
    }
    #[actix_web::test]
    async fn test_put_profile_e_with_old_1_new_size0() {
        let prfl_avatar_files_dir = config_prfl::get_test_config().prfl_avatar_files_dir;

        let name0_file = "test_put_profile_e_with_old_1_new_size0.png";
        let path_name0_file = format!("{}/{}", &prfl_avatar_files_dir, name0_file);
        png_files::save_file_png(&(path_name0_file.clone()), 1).unwrap();
        let path_name0_alias = format!("{}/{}", consts::ALIAS_AVATAR_FILES_DIR, name0_file);
        let name1_file = "test_put_profile_e_with_old_1_new_size0_new.png";
        let buf_png: &[u8] = &[];
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile", buf_png).filename(name1_file).content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let mut profiles = ProfileDbTest::profiles(&data_u.0);
        let profile1 = profiles.get_mut(0).unwrap();
        profile1.avatar = Some(path_name0_alias.clone());
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value)).set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name0_file).exists();
        let _ = fs::remove_file(&path_name0_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(!is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);
        assert!(profile_dto_res.avatar.is_none());
    }
    #[actix_web::test]
    async fn test_put_profile_f_with_old0_new_size0() {
        let name1_file = "test_put_profile_f_with_old0_new_size0.png";
        let buf_png: &[u8] = &[];
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("avatarfile", buf_png).filename(name1_file).content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
                .configure(ProfileDbTest::cfg_config_prfl(config_prfl::get_test_config()))
                .configure(UserRegistrDbTest::cfg_registr_db(UserRegistrDbTest::registrs(false)))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);
        assert!(profile_dto_res.avatar.is_none());
    }

    // ** put_profile_new_password **

    #[actix_web::test]
    async fn test_put_profile_new_password_no_data() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST); // 400

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        let expected_message = "Content type error";
        assert!(body_str.contains(expected_message));
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_empty_json_object() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(json!({}))
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST); // 400

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        let expected_message = "Json deserialize error: missing field";
        assert!(body_str.contains(expected_message));
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_field_value_empty() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let password_empty = "".to_string();
        let new_password_empty = "".to_string();
        let exp_err_vec = ApiError::validations(vec![
            user_models::validate_password(&password_empty).err().unwrap(),
            user_models::validate_password(&new_password_empty).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: password_empty, new_password: new_password_empty
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(exp_err_vec, app_err_vec);
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_field_value_min() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let password_min = UserMock::password_min();
        let new_password_min = UserMock::password_min();
        let exp_err_vec = ApiError::validations(vec![
            user_models::validate_password(&password_min).err().unwrap(),
            user_models::validate_password(&new_password_min).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: password_min, new_password: new_password_min
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(exp_err_vec, app_err_vec);
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_field_value_max() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let password_max = UserMock::password_max();
        let new_password_max = UserMock::password_max();
        let exp_err_vec = ApiError::validations(vec![
            user_models::validate_password(&password_max).err().unwrap(),
            user_models::validate_password(&new_password_max).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: password_max, new_password: new_password_max
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(exp_err_vec, app_err_vec);
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_field_value_wrong() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        let password_wrong = UserMock::password_wrong();
        let new_password_wrong = UserMock::password_wrong();
        let exp_err_vec = ApiError::validations(vec![
            user_models::validate_password(&password_wrong).err().unwrap(),
            user_models::validate_password(&new_password_wrong).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: password_wrong, new_password: new_password_wrong
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(exp_err_vec, app_err_vec);
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_invalid_dto_new_password_equal_old_value() {
        let old_password = "passwdP1C1".to_string();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let mut data_u = UserDbTest::users(&[USER]);
        let user1 = data_u.0.get_mut(0).unwrap();
        user1.password = hash_tools::encode_hash(old_password.clone()).unwrap(); // hashed
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: old_password.clone(), new_password: old_password
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);
        #[rustfmt::skip]
        check_app_err(app_err_vec, StatusCode::EXPECTATION_FAILED.as_u16(), &[user_models::MSG_PASSWORD_EQUAL_OLD_VALUE]);
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_invalid_hash_password() {
        let old_password = "passwdP1C1".to_string();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let mut data_u = UserDbTest::users(&[USER]);
        let user1 = data_u.0.get_mut(0).unwrap();
        user1.password = "invali_hash_password".to_string();
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: old_password.to_string(), new_password: "passwdJ3S9".to_string()
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CONFLICT); // 409

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::CONFLICT.as_u16());
        assert!(app_err.message.starts_with(err::MSG_INVALID_HASH));
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_invalid_password() {
        let old_password = "passwdP1C1".to_string();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let mut data_u = UserDbTest::users(&[USER]);
        let user1 = data_u.0.get_mut(0).unwrap();
        user1.password = hash_tools::encode_hash(old_password.clone()).unwrap(); // hashed
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: format!("{}a", old_password), new_password: "passwdJ3S9".to_string()
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED); // 401

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::UNAUTHORIZED.as_u16());
        assert_eq!(app_err.message, err::MSG_PASSWORD_INCORRECT);
    }
    #[actix_web::test]
    async fn test_put_profile_new_password_valid_data() {
        let old_password = "passwdP1C1".to_string();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let mut data_u = UserDbTest::users(&[USER]);
        let user1 = data_u.0.get_mut(0).unwrap();
        user1.password = hash_tools::encode_hash(old_password.clone()).unwrap(); // hashed
        let user1_profile = UserProfile::from(user1.clone());
        let user1_profile_dto = UserProfileDto::from(user1_profile);
        let profiles = ProfileDbTest::profiles(&data_u.0);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_profile_new_password)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(ProfileDbTest::cfg_profile_db(profiles))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/profiles_new_password")
            .insert_header(ProfileCtrlTest::header_auth(&token1))
            .set_json(NewPasswordUserProfileDto {
                password: old_password.to_string(), new_password: "passwdJ3S9".to_string()
            })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200

        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();

        let profile_dto_res: UserProfileDto = from_slice(&body).expect(MSG_FAILED_DESER);

        let json = json!(user1_profile_dto).to_string();
        let profile_dto_ser: UserProfileDto = from_slice(json.as_bytes()).expect(MSG_FAILED_DESER);

        assert_eq!(profile_dto_res.id, profile_dto_ser.id);
        assert_eq!(profile_dto_res.nickname, profile_dto_ser.nickname);
        assert_eq!(profile_dto_res.email, profile_dto_ser.email);
        assert_eq!(profile_dto_res.role, profile_dto_ser.role);
        assert_eq!(profile_dto_res.avatar, profile_dto_ser.avatar);
        assert_eq!(profile_dto_res.descript, profile_dto_ser.descript);
        assert_eq!(profile_dto_res.theme, profile_dto_ser.theme);
        assert_eq!(profile_dto_res.created_at, profile_dto_ser.created_at);
    }
}
