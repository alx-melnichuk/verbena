#[cfg(all(test, feature = "mockdata"))]
mod tests {
    use std::{fs, path};

    use actix_multipart::test::{TestFormField, create_form_data_payload_and_headers_from_fields};
    use actix_web::{
        self, App, body, dev,
        http::StatusCode,
        http::header::{CONTENT_TYPE, HeaderValue},
        test,
    };
    use chrono::{Duration, SecondsFormat, Utc};
    use serde_json::{self, Value, from_slice};
    use vrb_authent::{
        config_jwt,
        user_db::tests::{USER, USER1, USER1_ID, UserDbTest},
    };
    use vrb_common::{api_error::ApiError, consts, err};
    use vrb_tools::{cdis::coding, png_files};

    use crate::{
        config_strm,
        stream_controller::{config_post_stream_and_tags, delete_stream_and_tags, tests as StreamCtrlTest},
        stream_db::tests::StreamDbTest,
        stream_models::{self, StreamAndTagsDto, StreamMock},
    };

    const MSG_FAILED_DESER: &str = "Failed to deserialize response from JSON.";
    const MSG_REQUIRED_FIELD_MISSING_TITLE: &str = "Required field is missing \"title\"";
    const MSG_CONTENT_TYPE_NOT_FOUND: &str = "Could not find Content-Type header";

    // ** post_stream_and_tags **

    #[actix_web::test]
    async fn test_post_stream_and_tags_no_form() {
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_empty_form() {
        let (body, headers) = create_form_data_payload_and_headers_from_fields([]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST); // 400
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("text/plain; charset=utf-8"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&body);
        assert!(body_str.eq(MSG_REQUIRED_FIELD_MISSING_TITLE));
    }
    #[actix_web::test]
    async fn test_post_stream_and_tags_title_empty() {
        let title_empty = "".to_string();
        let tags = vec![];
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_title(&title_empty).err().unwrap(),
            stream_models::validate_tags(&tags).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields([
            TestFormField::new("title", title_empty).content_type(mime::TEXT_PLAIN),
        ]);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_field_name_min() {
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
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_field_name_max() {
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
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_starttime_now() {
        let title = StreamMock::title_enough();
        let starttime = Utc::now();
        let starttime_s = starttime.to_rfc3339_opts(SecondsFormat::Millis, true);
        #[rustfmt::skip]
        let mut exp_err_vec = ApiError::validations(vec![
            stream_models::validate_starttime(&starttime).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = StreamMock::tag_names_enough().iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("starttime", starttime_s.clone()).content_type(mime::TEXT_PLAIN),
        ].into_iter().chain(tag_vec).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_tags_min_amount() {
        let title = StreamMock::title_enough();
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
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
        ].into_iter().chain(tag_vec).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_tags_max_amount() {
        let title = StreamMock::title_enough();
        let tags_max_amount = StreamMock::tag_names_max();
        if tags_max_amount.len() == 0 {
            return;
        }
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_tags(&tags_max_amount).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags_max_amount.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
        ].into_iter().chain(tag_vec).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_tag_name_min() {
        let title = StreamMock::title_enough();
        let tags_name_min: Vec<String> = StreamMock::tag_names_min().into_iter().chain([StreamMock::tag_name_min()]).collect();
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_tags(&tags_name_min).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags_name_min.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
        ].into_iter().chain(tag_vec).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_tag_name_max() {
        let title = StreamMock::title_enough();
        let tags_name_max: Vec<String> = StreamMock::tag_names_min().into_iter().chain([StreamMock::tag_name_max()]).collect();
        #[rustfmt::skip]
        let exp_err_vec = ApiError::validations(vec![
            stream_models::validate_tags(&tags_name_max).err().unwrap(),
        ]);
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags_name_max.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
        ].into_iter().chain(tag_vec).collect();

        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
    async fn test_post_stream_and_tags_file_too_large() {
        let title = StreamMock::title_enough();
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = StreamMock::tag_names_enough().iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        let buf_png = png_files::get_buf_png(2);
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("logofile", buf_png).filename("file_too_large").content_type(mime::IMAGE_PNG),
        ].into_iter().chain(tag_vec).collect();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let mut config_strm = config_strm::get_test_config();
        config_strm.strm_logo_max_size = 160;
        let strm_logo_max_size = config_strm.strm_logo_max_size;
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
        let json = serde_json::json!({ "maxFileSize": strm_logo_max_size });
        assert_eq!(*app_err.params.get("invalidFileSize").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_post_stream_and_tags_invalid_file_type() {
        let title = StreamMock::title_enough();
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = StreamMock::tag_names_enough().iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        let buf_png = png_files::get_buf_png(1);
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("logofile", buf_png).filename("file_invalid_type").content_type(mime::IMAGE_BMP),
        ].into_iter().chain(tag_vec).collect();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let valid_file_types: Vec<String> = config_strm.strm_logo_valid_types.clone();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(StreamDbTest::streams(&[])))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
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
        let json = serde_json::json!({ "actualFileType": "image/bmp", "validFileType": &valid_file_types.join(",") });
        assert_eq!(*app_err.params.get("invalidFileType").unwrap(), json);
    }
    #[actix_web::test]
    async fn test_post_stream_and_tags_valid_data_without_logo_file() {
        let title = StreamMock::title_enough();
        let descript = StreamMock::descript_enough();
        let starttime = Utc::now() + Duration::minutes(2);
        let starttime_s = starttime.to_rfc3339_opts(SecondsFormat::Millis, true);
        let source = StreamMock::source_enough();
        let tags: Vec<String> = StreamMock::tag_names_enough();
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
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let user1_id = data_u.0.get(0).unwrap().id;
        let stream1_id = streams.get(0).unwrap().id.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;

        assert_eq!(resp.status(), StatusCode::CREATED); // 201
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);

        assert_eq!(stream_dto_res.id, stream1_id + 1);
        assert_eq!(stream_dto_res.user_id, user1_id);
        assert_eq!(stream_dto_res.title, title);
        assert_eq!(stream_dto_res.descript, descript);
        assert!(stream_dto_res.logo.is_none());
        #[rustfmt::skip]
        assert_eq!(stream_dto_res.starttime.to_rfc3339_opts(SecondsFormat::Millis, true), starttime_s);
        assert_eq!(stream_dto_res.source, source);
        assert_eq!(stream_dto_res.tags, tags);
    }
    #[actix_web::test]
    async fn test_post_stream_and_tags_valid_data_with_new_logo_file() {
        let title = StreamMock::title_enough();
        let descript = StreamMock::descript_enough();
        let starttime = Utc::now() + Duration::minutes(2);
        let starttime_s = starttime.to_rfc3339_opts(SecondsFormat::Millis, true);
        let source = StreamMock::source_enough();
        let tags: Vec<String> = StreamMock::tag_names_enough();
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        let buf_png = png_files::get_buf_png(1);
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("starttime", starttime_s.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("source", source.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("logofile", buf_png).filename("file_new_logo").content_type(mime::IMAGE_PNG),
        ].into_iter().chain(tag_vec).collect();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let user1_id = data_u.0.get(0).unwrap().id;
        let stream1_id = streams.get(0).unwrap().id.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;

        assert_eq!(resp.status(), StatusCode::CREATED); // 201
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);

        assert_eq!(stream_dto_res.id, stream1_id + 1);
        assert_eq!(stream_dto_res.user_id, user1_id);
        assert_eq!(stream_dto_res.title, title);
        assert_eq!(stream_dto_res.descript, descript);
        #[rustfmt::skip]
        assert_eq!(stream_dto_res.starttime.to_rfc3339_opts(SecondsFormat::Millis, true), starttime_s);
        assert_eq!(stream_dto_res.source, source);
        assert_eq!(stream_dto_res.tags, tags);

        let config_strm = config_strm::get_test_config();
        let strm_logo_files_dir = config_strm.strm_logo_files_dir;

        let stream_dto_res_logo = stream_dto_res.logo.unwrap_or("".to_string());
        let logo_name_full_path = stream_dto_res_logo.replacen(consts::ALIAS_LOGO_FILES_DIR, &strm_logo_files_dir, 1);
        let is_exists_logo_new = path::Path::new(&logo_name_full_path).exists();
        let _ = fs::remove_file(&logo_name_full_path);

        assert!(stream_dto_res_logo.len() > 0);
        assert!(stream_dto_res_logo.starts_with(consts::ALIAS_LOGO_FILES_DIR));
        assert!(is_exists_logo_new);

        let path_logo = path::PathBuf::from(stream_dto_res_logo);
        let file_stem = path_logo.file_stem().unwrap().to_str().unwrap().to_string();
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string();
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string();
        assert_eq!(file_stem_part1, user1_id.to_string());
        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = Utc::now().format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }
    #[actix_web::test]
    async fn test_post_stream_and_tags_valid_data_with_empty_file() {
        let title = StreamMock::title_enough();
        let descript = StreamMock::descript_enough();
        let starttime = Utc::now() + Duration::minutes(2);
        let starttime_s = starttime.to_rfc3339_opts(SecondsFormat::Millis, true);
        let source = StreamMock::source_enough();
        let tags: Vec<String> = StreamMock::tag_names_enough();
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        let buf_png: &[u8] = &[];
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("starttime", starttime_s.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("source", source.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("logofile", buf_png).filename("file_empty").content_type(mime::IMAGE_PNG),
        ].into_iter().chain(tag_vec).collect();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let config_strm = config_strm::get_test_config();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let user1_id = data_u.0.get(0).unwrap().id;
        let stream1_id = streams.get(0).unwrap().id.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CREATED); // 201
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        assert_eq!(stream_dto_res.id, stream1_id + 1);
        assert_eq!(stream_dto_res.user_id, user1_id);
        assert_eq!(stream_dto_res.title, title);
        assert_eq!(stream_dto_res.descript, descript);
        assert_eq!(stream_dto_res.logo, None);
        #[rustfmt::skip]
        assert_eq!(stream_dto_res.starttime.to_rfc3339_opts(SecondsFormat::Millis, true), starttime_s);
        assert_eq!(stream_dto_res.source, source);
        assert_eq!(stream_dto_res.tags, tags);
    }
    #[actix_web::test]
    async fn test_post_stream_and_tags_valid_data_with_convert_new_logo_file() {
        let title = StreamMock::title_enough();
        let descript = StreamMock::descript_enough();
        let starttime = Utc::now() + Duration::minutes(2);
        let starttime_s = starttime.to_rfc3339_opts(SecondsFormat::Millis, true);
        let source = StreamMock::source_enough();
        let tags: Vec<String> = StreamMock::tag_names_enough();
        #[rustfmt::skip]
        let tag_vec: Vec<TestFormField> = tags.iter()
            .map(|v| TestFormField::new("tags", v.clone()).content_type(mime::TEXT_PLAIN)).collect();
        let buf_png = png_files::get_buf_png(3);
        #[rustfmt::skip]
        let form_fields: Vec<TestFormField> = [
            TestFormField::new("title", title.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("descript", descript.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("starttime", starttime_s.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("source", source.clone()).content_type(mime::TEXT_PLAIN),
            TestFormField::new("logofile", buf_png).filename("file_convert_type").content_type(mime::IMAGE_PNG),
        ].into_iter().chain(tag_vec).collect();
        #[rustfmt::skip]
        let (body, headers) = create_form_data_payload_and_headers_from_fields(form_fields);
        let content_type_value = headers.get(CONTENT_TYPE).unwrap();
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let user1_id = data_u.0.get(0).unwrap().id;
        let stream1_id = streams.get(0).unwrap().id.clone();
        let mut config_strm = config_strm::get_test_config();
        let file_ext = "jpeg".to_string();
        config_strm.strm_logo_ext = Some(file_ext.clone());
        config_strm.strm_logo_max_width = 18;
        config_strm.strm_logo_max_height = 18;
        let strm_logo_files_dir = config_strm.strm_logo_files_dir.clone();

        #[rustfmt::skip]
        let app = test::init_service(
            App::new().configure(|config| config_post_stream_and_tags(config, config_strm.clone()))
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::post().uri("/api/streams")
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .insert_header((CONTENT_TYPE, content_type_value))
            .set_payload(body).to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::CREATED); // 201
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);

        assert_eq!(stream_dto_res.id, stream1_id + 1);
        assert_eq!(stream_dto_res.user_id, user1_id);
        assert_eq!(stream_dto_res.title, title);
        assert_eq!(stream_dto_res.descript, descript);
        #[rustfmt::skip]
        assert_eq!(stream_dto_res.starttime.to_rfc3339_opts(SecondsFormat::Millis, true), starttime_s);
        assert_eq!(stream_dto_res.source, source);
        assert_eq!(stream_dto_res.tags, tags);

        let stream_dto_res_logo = stream_dto_res.logo.unwrap_or("".to_string());
        let logo_name_full_path = stream_dto_res_logo.replacen(consts::ALIAS_LOGO_FILES_DIR, &strm_logo_files_dir, 1);

        let path = path::Path::new(&logo_name_full_path);
        let receiver_ext = path.extension().map(|s| s.to_str().unwrap().to_string()).unwrap();
        let is_exists_logo_new = path.exists();
        let _ = fs::remove_file(&logo_name_full_path);
        assert_eq!(file_ext, receiver_ext);
        assert!(stream_dto_res_logo.len() > 0);
        assert!(stream_dto_res_logo.starts_with(consts::ALIAS_LOGO_FILES_DIR));
        assert!(is_exists_logo_new);

        let path_logo = path::PathBuf::from(stream_dto_res_logo);
        let file_stem = path_logo.file_stem().unwrap().to_str().unwrap().to_string();
        let file_stem_parts: Vec<&str> = file_stem.split('_').collect();
        let file_stem_part1 = file_stem_parts.get(0).unwrap_or(&"").to_string();
        let file_stem_part2 = file_stem_parts.get(1).unwrap_or(&"").to_string();
        assert_eq!(file_stem_part1, user1_id.to_string());
        let date_time2 = coding::decode(&file_stem_part2, 1).unwrap();
        let date_format = "%Y-%m-%d %H:%M:%S"; // "%Y-%m-%d %H:%M:%S%.9f %z"
        let date_time2_s = date_time2.format(date_format).to_string(); // : 2024-02-06 09:55:41
        let now_s = Utc::now().format(date_format).to_string(); // : 2024-02-06 09:55:41
        assert_eq!(now_s, date_time2_s);
    }

    // ** delete_stream_and_tags **

    #[actix_web::test]
    async fn test_delete_stream_and_tags_invalid_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream_id_bad = format!("{}a", streams.get(0).unwrap().id);
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_stream_and_tags)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm::get_test_config()))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/streams/{}", stream_id_bad))
            .insert_header(StreamCtrlTest::header_auth(&token1))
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
    async fn test_delete_stream_and_tags_non_existent_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream1_id = streams.get(0).unwrap().id.clone();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_stream_and_tags)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm::get_test_config()))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/streams/{}", stream1_id + 1))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT); // 204
    }
    #[actix_web::test]
    async fn test_delete_stream_and_tags_existent_id() {
        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let streams = StreamDbTest::streams(&[USER1]);
        let stream1 = streams.get(0).unwrap().clone();
        let stream1_id = stream1.id;
        let stream1_dto: StreamAndTagsDto = stream1.into();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_stream_and_tags)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm::get_test_config()))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/streams/{}", stream1_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;

        assert_eq!(resp.status(), StatusCode::OK); // 200
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let json_stream1 = serde_json::json!(stream1_dto).to_string();
        let stream1_dto_org: StreamAndTagsDto = from_slice(json_stream1.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(stream_dto_res, stream1_dto_org);
    }
    #[actix_web::test]
    async fn test_delete_stream_and_tags_with_img() {
        let config_strm = config_strm::get_test_config();
        let name0_file = "test_delete_stream_and_tags_with_img.png";
        let path_name0_file = format!("{}/{}", &config_strm.strm_logo_files_dir, name0_file);
        png_files::save_buf_png(&path_name0_file, png_files::get_buf_png(1)).unwrap();
        let path_name0_alias = format!("{}/{}", consts::ALIAS_LOGO_FILES_DIR, name0_file);

        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let mut streams = StreamDbTest::streams(&[USER1]);
        let stream1 = streams.get_mut(0).unwrap();
        stream1.logo = Some(path_name0_alias);
        let stream2 = stream1.clone();
        let stream2_id = stream2.id;
        let stream2_dto: StreamAndTagsDto = stream2.into();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_stream_and_tags)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/streams/{}", stream2_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;

        let is_exists_img_old = path::Path::new(&path_name0_file).exists();
        let _ = fs::remove_file(&path_name0_file);

        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(!is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let json_stream = serde_json::json!(stream2_dto).to_string();
        let stream_dto_org: StreamAndTagsDto = from_slice(json_stream.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(stream_dto_res, stream_dto_org);
    }
    #[actix_web::test]
    async fn test_delete_stream_and_tags_with_img_not_alias() {
        let config_strm = config_strm::get_test_config();
        let name0_file = "test_delete_stream_and_tags_with_img_not_alias.png";
        let path_name0_file = format!("{}/{}", &config_strm.strm_logo_files_dir, name0_file);
        png_files::save_buf_png(&path_name0_file, png_files::get_buf_png(1)).unwrap();
        let path_name0_logo = format!("/not_alias{}/{}", consts::ALIAS_LOGO_FILES_DIR, name0_file);

        let token1 = config_jwt::tests::get_token(USER1_ID);
        let data_u = UserDbTest::users(&[USER]);
        let mut streams = StreamDbTest::streams(&[USER1]);
        let stream1 = streams.get_mut(0).unwrap();
        stream1.logo = Some(path_name0_logo);
        let stream2 = stream1.clone();
        let stream2_id = stream2.id;
        let stream2_dto: StreamAndTagsDto = stream2.into();
        #[rustfmt::skip]
        let app = test::init_service(
            App::new().service(delete_stream_and_tags)
                .configure(config_jwt::tests::cfg_config_jwt(config_jwt::tests::get_config()))
                .configure(UserDbTest::cfg_user_db(data_u))
                .configure(StreamDbTest::cfg_config_strm(config_strm))
                .configure(StreamDbTest::cfg_stream_db(streams))
        ).await;
        #[rustfmt::skip]
        let req = test::TestRequest::delete().uri(&format!("/api/streams/{}", stream2_id))
            .insert_header(StreamCtrlTest::header_auth(&token1))
            .to_request();

        let resp: dev::ServiceResponse = test::call_service(&app, req).await;

        let is_exists_img_old = path::Path::new(&path_name0_file).exists();
        let _ = fs::remove_file(&path_name0_file);

        assert_eq!(resp.status(), StatusCode::OK); // 200
        assert!(is_exists_img_old);
        #[rustfmt::skip]
        assert_eq!(resp.headers().get(CONTENT_TYPE).unwrap(), HeaderValue::from_static("application/json"));
        let body = body::to_bytes(resp.into_body()).await.unwrap();
        let stream_dto_res: StreamAndTagsDto = from_slice(&body).expect(MSG_FAILED_DESER);
        let json_stream = serde_json::json!(stream2_dto).to_string();
        let stream_dto_org: StreamAndTagsDto = from_slice(json_stream.as_bytes()).expect(MSG_FAILED_DESER);
        assert_eq!(stream_dto_res, stream_dto_org);
    }
}
