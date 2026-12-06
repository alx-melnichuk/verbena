#[cfg(all(test, feature = "mockdata"))]
mod tests {
    use std::{borrow::Cow, fs, path};

    use actix_multipart::test::{TestFormField, create_form_data_payload_and_headers_from_fields};
    use actix_web::{
        self, App, body, dev,
        http::{
            StatusCode,
            header::{CONTENT_TYPE, HeaderValue},
        },
        test,
    };
    use chrono::{Duration, SecondsFormat, Utc};
    use serde_json::{Value, from_slice, json};
    use vrb_authent::{
        config_jwt,
        user_db::tests::{ADMIN, USER, USER1, USER1_ID, USER2, UserDbTest},
    };
    use vrb_common::{api_error::ApiError, consts, err, validators};
    use vrb_db::enm_stream_state::StreamState;
    use vrb_tools::{cdis::coding, png_files};

    use crate::{
        config_strm,
        stream_controller::{
            MSG_EXIST_IS_ACTIVE_STREAM, MSG_INVALID_STREAM_STATE, config_put_stream_and_tags, put_toggle_state, tests as StreamCtrlTest,
        },
        stream_db::tests::StreamDbTest,
        stream_models::{self, ModifyStreamAndTagsDto, StreamAndTagsDto, StreamMock, ToggleStreamStateDto},
    };

    const MSG_FAILED_DESER: &str = "Failed to deserialize response from JSON.";
    const MSG_CONTENT_TYPE_NOT_FOUND: &str = "Could not find Content-Type header";

    // ** put_stream_and_tags **

    #[actix_web::test]
    async fn test_put_stream_and_tags_no_form() {
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/1"))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST); // 400
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert!(body_str.contains(MSG_CONTENT_TYPE_NOT_FOUND));
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_empty_form() {
        let (body, headers) = create_form_data_payload_and_headers_from_fields([]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/1"))
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
        let names2 = [ModifyStreamAndTagsDto::valid_names(), vec!["logofile"]].concat().join(",");
        assert_eq!(names1, &names2);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_invalid_id() {
        let stream_id_bad = "100a".to_string();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", "".to_string()).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", &stream_id_bad))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND); // 404
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert_eq!(body_str, format!("can not parse \"{}\" to a u32", stream_id_bad));
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_field_name_min() {
        let title_min = StreamMock::title_min();
        let descript_min = StreamMock::descript_min();
        let source_min = StreamMock::source_min();
        let tags_min = vec![StreamMock::tag_name_min()];

        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_title(&title_min).err().unwrap(),
            stream_models::validate_descript(&descript_min).err().unwrap(),
            stream_models::validate_source(&source_min).err().unwrap(),
            stream_models::validate_tags(&tags_min).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", title_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("source", source_min).content_type(mime::TEXT_PLAIN),
            TestFormField::new("tags", tags_min[0].clone()).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
    async fn test_put_stream_and_tags_field_name_max() {
        let title_max = StreamMock::title_max();
        let descript_max = StreamMock::descript_max();
        let source_max = StreamMock::source_max();
        let tags_max = vec![StreamMock::tag_name_max()];

        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_title(&title_max).err().unwrap(),
            stream_models::validate_descript(&descript_max).err().unwrap(),
            stream_models::validate_source(&source_max).err().unwrap(),
            stream_models::validate_tags(&tags_max).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", title_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("source", source_max).content_type(mime::TEXT_PLAIN),
            TestFormField::new("tags", tags_max[0].clone()).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
    async fn test_put_stream_and_tags_starttime_now() {
        let starttime = Utc::now();
        let starttime_s = starttime.to_rfc3339_opts(SecondsFormat::Millis, true);
        #[rustfmt::skip]
        let mut exp_err_vec = ApiError::validations(vec![
            stream_models::validate_starttime(&starttime).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("starttime", starttime_s).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED); // 417
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let mut app_err_vec: Vec<ApiError> = from_slice(&body).expect(MSG_FAILED_DESER);

        let exp_err_start = exp_err_vec[0].params.get_mut("minValidDateTime").unwrap();
        exp_err_start["minDateTime"] = Value::String(exp_err_start["minDateTime"].as_str().unwrap()[0..19].to_string());

        let app_err_start = app_err_vec[0].params.get_mut("minValidDateTime").unwrap();
        app_err_start["minDateTime"] = Value::String(app_err_start["minDateTime"].as_str().unwrap()[0..19].to_string());

        assert_eq!(exp_err_vec, app_err_vec);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_tags_min_amount() {
        let tags_min_amount = StreamMock::tag_names_min();
        if tags_min_amount.len() == 0 {
            return;
        }
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_tags(&tags_min_amount).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags_min_amount.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(tag_vec);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
    async fn test_put_stream_and_tags_tags_max_amount() {
        let tags_max_amount = StreamMock::tag_names_max();
        if tags_max_amount.len() == 0 {
            return;
        }
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_tags(&tags_max_amount).err().unwrap()
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags_max_amount.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(tag_vec);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
    async fn test_put_stream_and_tags_tag_name_min() {
        let tags_name_min: Vec<String> = StreamMock::tag_names_min().into_iter().chain([StreamMock::tag_name_min()]).collect();
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_tags(&tags_name_min).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags_name_min.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(tag_vec);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
    async fn test_put_stream_and_tags_tag_name_max() {
        let tags_name_min: Vec<String> = StreamMock::tag_names_min().into_iter().chain([StreamMock::tag_name_max()]).collect();
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_tags(&tags_name_min).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags_name_min.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(tag_vec);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
    async fn test_put_stream_and_tags_file_too_large() {
        let buf_png = png_files::get_buf_png(2);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("logofile", buf_png).filename("file_too_large").content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let mut config_strm = config_strm::get_test_config();
        config_strm.strm_logo_max_size = 160;
        let strm_logo_max_size = config_strm.strm_logo_max_size;
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE); // 413
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::PAYLOAD_TOO_LARGE.as_u16());
        assert_eq!(app_err.message, err::MSG_FILE_TOO_LARGE);
        #[rustfmt::skip]
        let json = json!({ "maxFileSize": strm_logo_max_size });
        assert_eq!(*app_err.params.get("invalidFileSize").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_invalid_file_type() {
        let buf_png = png_files::get_buf_png(1);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("logofile", buf_png).filename("invalid_file_type").content_type(mime::IMAGE_BMP),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let valid_file_types: Vec<String> = config_strm.strm_logo_valid_types.clone();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri("/api/streams/1")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE); // 415
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::UNSUPPORTED_MEDIA_TYPE.as_u16());
        assert_eq!(app_err.message, err::MSG_INVALID_FILE_TYPE);
        #[rustfmt::skip]
        let json = json!({ "actualFileType": "image/bmp", "validFileType": &valid_file_types.join(",") });
        assert_eq!(*app_err.params.get("invalidFileType").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_non_existent_id() {
        let title = StreamMock::title_enough();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", title).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id = streams.get(0).unwrap().id.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put()
            .uri(&format!("/api/streams/{}", stream_id + 1))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT); // 204
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_another_user() {
        let title = StreamMock::title_enough();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", title).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER, USER]);
        let streams = StreamDbTest::streams(&[USER1, USER2]);
        let stream2_id = streams.get(1).unwrap().id.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream2_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT); // 204
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_another_user_by_admin() {
        let title = format!("{}b", StreamMock::title_min());
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", title).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[ADMIN, USER]);
        let streams = StreamDbTest::streams(&[USER1, USER2]);
        let stream2 = streams.get(1).unwrap().clone();
        let app = test::init_service(
            App::new()
                .configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams)),
        )
        .await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream2.id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT); // 204
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_valid_data_without_file() {
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream = streams.get(0).unwrap().clone();
        let user_id = stream.user_id;
        let title = format!("{}_a", stream.title.clone());
        let descript = format!("{}_a", stream.descript.clone());
        let logo = stream.logo.clone();
        let starttime = stream.starttime.clone() + Duration::days(1);
        let starttime_s = starttime.to_rfc3339_opts(SecondsFormat::Millis, true);
        let source = format!("{}_a", stream.source.to_string());
        let tags: Vec<String> = stream.tags.clone().iter().map(|v| format!("{}_a", v)).collect();
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("starttime", starttime_s.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("source", source.clone()).content_type(mime::TEXT_PLAIN),
            ].into_iter().chain(tag_vec).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream.id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);

        assert_eq!(stream_dto_res.id, stream.id);
        assert_eq!(stream_dto_res.user_id, user_id);
        assert_eq!(stream_dto_res.title, title);
        assert_eq!(stream_dto_res.descript, descript);
        assert_eq!(stream_dto_res.logo, logo);
        #[rustfmt::skip]
        assert_eq!(stream_dto_res.starttime.to_rfc3339_opts(SecondsFormat::Millis, true), starttime_s);
        assert_eq!(stream_dto_res.live, stream.live);
        assert_eq!(stream_dto_res.state, stream.state);
        assert_eq!(stream_dto_res.started, stream.started);
        assert_eq!(stream_dto_res.stopped, stream.stopped);
        assert_eq!(stream_dto_res.source, source);
        assert_eq!(stream_dto_res.tags, tags);
        // DateTime.to_rfc3339_opts(SecondsFormat::Millis, true) => "2018-01-26T18:30:09.113Z"
        // DateTime.to_rfc3339_opts(SecondsFormat::Secs, true)   => "2018-01-26T18:30:09Z"
        let old_created_at = stream.created_at.to_rfc3339_opts(SecondsFormat::Secs, true);
        #[rustfmt::skip]
        assert_eq!(stream_dto_res.created_at.to_rfc3339_opts(SecondsFormat::Secs, true), old_created_at);
        let old_updated_at = stream.updated_at.to_rfc3339_opts(SecondsFormat::Secs, true);
        #[rustfmt::skip]
        assert_eq!(stream_dto_res.updated_at.to_rfc3339_opts(SecondsFormat::Secs, true), old_updated_at);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_a_with_old0_new1() {
        let buf_png = png_files::get_buf_png(1);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("logofile", buf_png).filename("file_old0_new1.png").content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let user1_id = data_u.0.get(0).unwrap().id;
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id = streams.get(0).unwrap().id.clone();
        let strm_logo_files_dir = config_strm.strm_logo_files_dir.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        let now = Utc::now();
        #[rustfmt::skip]
            assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let stream_dto_res_img = stream_dto_res.logo.unwrap_or("".to_string());
        let img_name_full_path = stream_dto_res_img.replacen(consts::ALIAS_LOGO_FILES_DIR, &strm_logo_files_dir, 1);
        let is_exists_img_new = path::Path::new(&img_name_full_path).exists();
        let _ = fs::remove_file(&img_name_full_path);
        assert!(stream_dto_res_img.len() > 0);
        assert!(stream_dto_res_img.starts_with(consts::ALIAS_LOGO_FILES_DIR));
        assert!(is_exists_img_new);

        let path_img = path::PathBuf::from(stream_dto_res_img);
        let file_stem = path_img.file_stem().unwrap().to_str().unwrap().to_string(); // file_stem: "1100_3226061294TF"
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string(); // file_stem_part1: "1100"
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string(); // file_stem_part2: "3226061294TF"
        assert_eq!(file_stem_part1, user1_id.to_string());
        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = now.format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_b_with_old0_new1_convert() {
        let buf_png = png_files::get_buf_png(3);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("logofile", buf_png).filename("file_convert").content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let mut config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let user1_id = data_u.0.get(0).unwrap().id;
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id = streams.get(0).unwrap().id.clone();
        let file_ext = "jpeg".to_string();
        config_strm.strm_logo_ext = Some(file_ext.clone());
        config_strm.strm_logo_max_width = 18;
        config_strm.strm_logo_max_height = 18;
        let strm_logo_files_dir = config_strm.strm_logo_files_dir.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
            let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream_id))
                .insert_header(StreamCtrlTest::header_auth(&token1))
                .insert_header((CONTENT_TYPE, content_type_value))
                .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        let now = Utc::now();
        #[rustfmt::skip]
            assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let stream_dto_res_img = stream_dto_res.logo.unwrap_or("".to_string());
        let img_name_full_path = stream_dto_res_img.replacen(consts::ALIAS_LOGO_FILES_DIR, &strm_logo_files_dir, 1);
        let path = path::Path::new(&img_name_full_path);
        let receiver_ext = path.extension().map(|s| s.to_str().unwrap().to_string()).unwrap();
        let is_exists_img_new = path.exists();
        let _ = fs::remove_file(&img_name_full_path);
        assert_eq!(file_ext, receiver_ext);
        assert!(stream_dto_res_img.len() > 0);
        assert!(stream_dto_res_img.starts_with(consts::ALIAS_LOGO_FILES_DIR));
        assert!(is_exists_img_new);

        let path_img = path::PathBuf::from(stream_dto_res_img);
        let file_stem = path_img.file_stem().unwrap().to_str().unwrap().to_string(); // file_stem: "1100_3226061294TF"
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string(); // file_stem_part1: "1100"
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string(); // file_stem_part2: "3226061294TF"
        assert_eq!(file_stem_part1, user1_id.to_string());
        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = now.format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_c_with_old1_new1() {
        let config_strm = config_strm::get_test_config();
        let strm_logo_files_dir = config_strm.strm_logo_files_dir.clone();

        let name0_file = "test_put_stream_c_with_old1_new1.png";
        let path_name0_file = format!("{}/{}", &strm_logo_files_dir, name0_file);
        let buf_png: &[u8] = png_files::get_buf_png(1);
        png_files::save_buf_png(&path_name0_file, buf_png).unwrap();
        let path_name0_alias = format!("{}/{}", consts::ALIAS_LOGO_FILES_DIR, name0_file);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("logofile", buf_png).filename("file_old1_new1").content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let user1_id = data_u.0.get(0).unwrap().id;
        let mut streams = StreamDbTest::streams(&[USER1]);
        let stream = streams.get_mut(0).unwrap();
        stream.logo = Some(path_name0_alias);
        let stream_id = stream.id;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name0_file).exists();
        let _ = fs::remove_file(&path_name0_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(!is_exists_img_old);
        let now = Utc::now();
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let stream_dto_res_img = stream_dto_res.logo.unwrap_or("".to_string());
        let img_name_full_path = stream_dto_res_img.replacen(consts::ALIAS_LOGO_FILES_DIR, &strm_logo_files_dir, 1);
        let is_exists_img_new = path::Path::new(&img_name_full_path).exists();
        let _ = fs::remove_file(&img_name_full_path);
        assert!(stream_dto_res_img.len() > 0);
        assert!(stream_dto_res_img.starts_with(consts::ALIAS_LOGO_FILES_DIR));
        assert!(is_exists_img_new);

        let path_img = path::PathBuf::from(stream_dto_res_img);
        let file_stem = path_img.file_stem().unwrap().to_str().unwrap().to_string(); // file_stem: "1100_3226061294TF"
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string(); // file_stem_part1: "1100"
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string(); // file_stem_part2: "3226061294TF"
        assert_eq!(file_stem_part1, user1_id.to_string());

        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = now.format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_d_with_old1_new0() {
        let config_strm = config_strm::get_test_config();
        let strm_logo_files_dir = config_strm.strm_logo_files_dir.clone();

        let name0_file = "test_put_stream_d_with_old1_new0.png";
        let path_name0_file = format!("{}/{}", &strm_logo_files_dir, name0_file);
        png_files::save_buf_png(&path_name0_file, png_files::get_buf_png(1)).unwrap();
        let path_name0_alias = format!("{}/{}", consts::ALIAS_LOGO_FILES_DIR, name0_file);

        let title = StreamMock::title_enough();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", title).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let mut streams = StreamDbTest::streams(&[USER1]);
        let stream = streams.get_mut(0).unwrap();
        stream.logo = Some(path_name0_alias.clone());
        let stream_id = stream.id;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let stream_dto_res_img = stream_dto_res.logo.unwrap_or("".to_string());
        assert!(stream_dto_res_img.len() > 0);
        assert!(stream_dto_res_img.starts_with(consts::ALIAS_LOGO_FILES_DIR));
        assert_eq!(&path_name0_alias, &stream_dto_res_img);
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_e_with_old1_new_size0() {
        let config_strm = config_strm::get_test_config();
        let strm_logo_files_dir = config_strm.strm_logo_files_dir.clone();

        let name0_file = "test_put_stream_e_with_old1_new1_size0.png";
        let path_name0_file = format!("{}/{}", &strm_logo_files_dir, name0_file);
        png_files::save_buf_png(&path_name0_file, png_files::get_buf_png(1)).unwrap();
        let path_name0_alias = format!("{}/{}", consts::ALIAS_LOGO_FILES_DIR, name0_file);

        let buf_png: &[u8] = &[];
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("logofile", buf_png).filename("file_old1_empty_new").content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let mut streams = StreamDbTest::streams(&[USER1]);
        let stream = streams.get_mut(0).unwrap();
        stream.logo = Some(path_name0_alias);
        let stream_id = stream.id;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        let is_exists_img_old = path::Path::new(&path_name0_file).exists();
        let _ = fs::remove_file(&path_name0_file);
        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(!is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        assert!(stream_dto_res.logo.is_none());
    }
    #[actix_web::test]
    async fn test_put_stream_and_tags_f_with_old0_new_size0() {
        let buf_png: &[u8] = &[];
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("logofile", buf_png).filename("file_old0_new1_size0").content_type(mime::IMAGE_PNG),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id = streams.get(0).unwrap().id.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_put_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/{}", stream_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::OK); // 200
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        assert!(stream_dto_res.logo.is_none());
    }

    // ** put_toggle_state **

    #[actix_web::test]
    async fn test_put_toggle_state_no_data() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_toggle_state)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[USER1])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/1"))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST); // 400
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert!(body_str.contains("Content type error"));
    }
    #[actix_web::test]
    async fn test_put_toggle_state_empty_json_object() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_toggle_state)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[USER1])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/1"))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .set_json(json!({}))
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST); // 400
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert!(body_str.contains("Json deserialize error: missing field"));
    }
    #[actix_web::test]
    async fn test_put_toggle_state_invalid_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id = streams.get(0).unwrap().id.clone();
        let stream_id_bad = format!("{}a", stream_id);
        let new_state = streams.get(0).unwrap().state.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_toggle_state)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/{}", stream_id_bad))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .set_json(ToggleStreamStateDto{ state: new_state })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND); // 404
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert_eq!(body_str, format!("can not parse \"{}\" to a u32", stream_id_bad));
    }
    #[actix_web::test]
    async fn test_put_toggle_state_non_existent_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id2 = streams.get(0).unwrap().id.clone() + 1;
        let new_state = streams.get(0).unwrap().state.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_toggle_state)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/{}", stream_id2))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .set_json(ToggleStreamStateDto{ state: new_state })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT); // 204
    }
    #[actix_web::test]
    async fn test_put_toggle_state_invalid_state() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id = streams.get(0).unwrap().id.clone();
        let new_state = streams.get(0).unwrap().state.clone();
        let old_state = new_state;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_toggle_state)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/{}", stream_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .set_json(ToggleStreamStateDto{ state: new_state })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NOT_ACCEPTABLE); // 406
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::NOT_ACCEPTABLE.as_u16());
        assert_eq!(&app_err.message, MSG_INVALID_STREAM_STATE);
        #[rustfmt::skip]
        let json = json!({ "oldState": &old_state, "newState": &new_state });
        assert_eq!(*app_err.params.get("invalidState").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_put_toggle_state_not_acceptable() {
        let buff = [
            // [Started, Paused] -> Preparing
            (StreamState::Started, StreamState::Preparing),
            (StreamState::Paused, StreamState::Preparing),
            // [Waiting, Stopped] -> Started
            (StreamState::Waiting, StreamState::Started),
            (StreamState::Stopped, StreamState::Started),
            // [Waiting, Stopped, Preparing] -> Paused
            (StreamState::Waiting, StreamState::Paused),
            (StreamState::Stopped, StreamState::Paused),
            (StreamState::Preparing, StreamState::Paused),
            // Waiting -> Stopped
            (StreamState::Waiting, StreamState::Stopped),
        ];
        for (old_state, new_state) in buff {
            let token1 = config_jwt::tests::get_token(USER1_ID);
            let data_u = UserDbTest::users(&[USER]);
            let mut streams = StreamDbTest::streams(&[USER1]);

            let stream = streams.get_mut(0).unwrap();
            stream.state = old_state;
            let stream_id = stream.id;
            #[rustfmt::skip]
            let app = test::init_service(
                App::new().service(put_toggle_state)
                    .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                    .configure(UserDbTest::cfg_user_db(data_u))
                    .configure(StreamDbTest::cfg_stream_db(streams))
            ).await;
            #[rustfmt::skip]
            let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/{}", stream_id))
                .insert_header(StreamCtrlTest::header_auth(&token1))
                .set_json(ToggleStreamStateDto{ state: new_state })
                .to_request();
            let resp: dev::ServiceResponse = test::call_service(&app, req).await;
            assert_eq!(resp.status(), StatusCode::NOT_ACCEPTABLE); // 406
            #[rustfmt::skip]
            assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
            let body = body::to_bytes(resp.into_body()).await.unwrap();
            let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
            assert_eq!(app_err.status, StatusCode::NOT_ACCEPTABLE.as_u16());
            assert_eq!(&app_err.message, MSG_INVALID_STREAM_STATE);
            #[rustfmt::skip]
            let json = json!({ "oldState": &old_state, "newState": &new_state });
            assert_eq!(*app_err.params.get("invalidState").unwrap(), json);
        }
    }
    #[actix_web::test]
    async fn test_put_toggle_state_conflict() {
        let old_state = StreamState::Waiting;
        let new_state = StreamState::Preparing;
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let mut streams = StreamDbTest::streams(&[USER1, USER1]);
        let stream1 = streams.get_mut(0).unwrap();

        stream1.state = old_state;
        let stream1_id = stream1.id;
        let stream2_title = "title_2";
        let stream2 = streams.get_mut(1).unwrap();
        stream2.title = stream2_title.into();
        stream2.state = StreamState::Preparing;
        stream2.live = true;
        let stream2_id = stream2.id;
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(put_toggle_state)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/{}", stream1_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .set_json(ToggleStreamStateDto{ state: new_state })
            .to_request();
        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CONFLICT); // 409
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let app_err: ApiError = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(app_err.status, StatusCode::CONFLICT.as_u16());
        assert_eq!(&app_err.message, MSG_EXIST_IS_ACTIVE_STREAM);
        let json = json!({ "id": stream2_id, "title": &stream2_title });
        assert_eq!(*app_err.params.get("activeStream").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_put_toggle_state_ok() {
        let buff = [
            (StreamState::Preparing, StreamState::Started),
            (StreamState::Started, StreamState::Paused),
            (StreamState::Paused, StreamState::Started),
            (StreamState::Started, StreamState::Stopped),
            (StreamState::Paused, StreamState::Stopped),
        ];
        for (old_state, new_state) in buff {
            let token1 = config_jwt::tests::get_token(USER1_ID);
            let data_u = UserDbTest::users(&[USER]);
            let mut streams = StreamDbTest::streams(&[USER1]);
            let stream = streams.get_mut(0).unwrap();
            stream.state = old_state;
            let stream_id = stream.id;
            let stream_user_id = stream.user_id;
            let new_live = vec![StreamState::Preparing, StreamState::Started, StreamState::Paused].contains(&new_state);
            #[rustfmt::skip]
            let app = test::init_service(
                App::new().service(put_toggle_state)
                    .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                    .configure(UserDbTest::cfg_user_db(data_u))
                    .configure(StreamDbTest::cfg_stream_db(streams))
            ).await;
            #[rustfmt::skip]
            let req = test::TestRequest::put().uri(&format!("/api/streams/toggle/{}", stream_id))
                .insert_header(StreamCtrlTest::header_auth(&token1))
                .set_json(ToggleStreamStateDto{ state: new_state })
                .to_request();
            let resp: dev::ServiceResponse = test::call_service(&app, req).await;
            assert_eq!(resp.status(), StatusCode::OK); // 200
            #[rustfmt::skip]
            assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
            let body = body::to_bytes(resp.into_body()).await.unwrap();
            let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
            assert_eq!(stream_dto_res.id, stream_id);
            assert_eq!(stream_dto_res.user_id, stream_user_id);
            assert_eq!(stream_dto_res.state, new_state);
            assert_eq!(stream_dto_res.live, new_live);
        }
    }
}
