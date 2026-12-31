use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, plugins, router};
use tower::ServiceExt;

async fn body_string(response: axum::http::Response<Body>) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn cookie_from(response: &axum::http::Response<Body>) -> String {
    response
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn rusto_studio_motion_states_and_react_native_export() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("rustpress-rusto-{nanos}"));
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
    let app = router(state);

    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/setup")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "login=admin&email=admin@example.com&password=password1",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("login=admin&password=password1"))
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = cookie_from(&login);
    let admin = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let admin_html = body_string(admin).await;
    let csrf = admin_html
        .split("name=\"csrf_token\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();

    plugins::set_enabled(&pool, "visual-editor", true)
        .await
        .unwrap();

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/pages")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Wallet+App&slug=wallet-app&body_markdown=Fallback&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
    let post_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'wallet-app'")
        .fetch_one(&pool)
        .await
        .unwrap();

    // Open Rusto Studio page
    let studio = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/visual/{post_id}"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(studio.status(), StatusCode::OK);
    let studio_html = body_string(studio).await;
    assert!(studio_html.contains("id=\"rusto-root\""));
    assert!(studio_html.contains("Mobile App Shell"));
    assert!(studio_html.contains("bottom-nav"));

    // Save a Mobile + Motion + State Rusto document
    let doc = serde_json::json!({
        "version": 1,
        "mode": "mobile",
        "tokens": { "primary": "#3b6cf4", "surface": "#ffffff", "ink": "#0f172a" },
        "elements": [
            {
                "id": "bar1",
                "name": "Top Bar",
                "kind": "widget",
                "widget": "app-bar",
                "settings": { "text": "Rusto Pay", "label": "Profile" }
            },
            {
                "id": "grid1",
                "name": "Cards Grid",
                "kind": "container",
                "style": {
                    "desktop": {
                        "display": "grid",
                        "grid_template_columns": "repeat(2, minmax(0, 1fr))",
                        "gap": "16px",
                        "padding": "16px"
                    },
                    "mobile": { "grid_template_columns": "1fr" }
                },
                "states": {
                    "hover": { "box_shadow": "0 12px 28px rgba(15, 23, 42, 0.16)" }
                },
                "motion": {
                    "preset": "fade-up",
                    "trigger": "scroll",
                    "duration_ms": 600,
                    "easing": "spring",
                    "hover_effect": "lift"
                },
                "children": [
                    {
                        "id": "card1",
                        "kind": "widget",
                        "widget": "card",
                        "settings": { "text": "$4,200.00", "body": "Checking balance", "label": "Send", "href": "/send" }
                    },
                    {
                        "id": "sw1",
                        "kind": "widget",
                        "widget": "switch",
                        "settings": { "text": "Instant Alerts" }
                    }
                ]
            },
            {
                "id": "bnav1",
                "kind": "widget",
                "widget": "bottom-nav",
                "settings": { "items": "Home|/\nCards|/cards\nProfile|/profile" }
            }
        ]
    });

    let save = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": doc }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save.status(), StatusCode::NO_CONTENT);

    // Public HTML + scoped CSS
    let public = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wallet-app")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(public.status(), StatusCode::OK);
    let pub_html = body_string(public).await;
    assert!(pub_html.contains("Rusto Pay"));
    assert!(pub_html.contains("ve-motion-fade-up ru-scroll-reveal ru-hover-lift"));
    assert!(pub_html.contains("data-ru-scroll=\"1\""));
    assert!(pub_html.contains("ve-bottom-nav"));

    let css = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/visual/posts/{post_id}/css"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(css.status(), StatusCode::OK);
    let css_text = body_string(css).await;
    assert!(css_text.contains("--rusto-primary:#3b6cf4"));
    assert!(css_text.contains("display:grid;"));
    assert!(css_text.contains(".ve-grid1:hover{"));
    assert!(css_text.contains("--ru-dur:600ms;"));

    // React Native TSX export (GET + POST live)
    let rn = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/admin/visual/{post_id}/export?format=react-native&download=1"
                ))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rn.status(), StatusCode::OK);
    assert!(
        rn.headers()
            .get(header::CONTENT_DISPOSITION)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("wallet-app.tsx")
    );
    let rn_code = body_string(rn).await;
    assert!(rn_code.contains("export default function WalletAppScreen()"));
    assert!(rn_code.contains("function MotionBox("));
    assert!(rn_code.contains("StyleSheet.create({"));
    assert!(rn_code.contains("Rusto Pay"));
    assert!(rn_code.contains("Instant Alerts"));
    assert!(rn_code.contains("bottomNav"));

    // Standalone HTML export
    let html_exp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/visual/{post_id}/export?format=html"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(html_exp.status(), StatusCode::OK);
    let html_code = body_string(html_exp).await;
    assert!(html_code.contains("<!DOCTYPE html>"));
    assert!(html_code.contains("ve-motion-fade-up"));

    // Activity Log recorded rusto.save
    let act = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/activity")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(body_string(act).await.contains("rusto.save"));

    // Save a reusable kit and verify GET /admin/visual/templates returns it + custom keyframe export
    let tpl_save = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/visual/templates")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({
                        "csrf_token": csrf,
                        "name": "Reusable Banner",
                        "kind": "mobile",
                        "document": {
                            "version": 1,
                            "elements": [{
                                "id": "kf1",
                                "kind": "widget",
                                "widget": "heading",
                                "settings": { "text": "Global Promo", "tag": "h2" },
                                "motion": {
                                    "preset": "custom",
                                    "duration_ms": 750,
                                    "custom": { "from_opacity": 0.0, "to_opacity": 1.0, "from_y": 24, "to_y": 0, "from_scale": 0.9, "to_scale": 1.0 }
                                }
                            }]
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tpl_save.status(), StatusCode::NO_CONTENT);

    let tpls = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/visual/templates")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tpls.status(), StatusCode::OK);
    assert!(body_string(tpls).await.contains("Reusable Banner"));

    // Blank canvas + Lucide icons + CSP-safe SaaS dashboard widgets (zero inline style attributes)
    let saas_doc = serde_json::json!({
        "version": 1,
        "mode": "web",
        "layout": "canvas",
        "elements": [
            { "id": "ic1", "kind": "widget", "widget": "icon", "settings": { "icon": "brain", "size": "20" } },
            { "id": "pr1", "kind": "widget", "widget": "progress", "settings": { "text": "Credits", "label_right": "128 of 500", "number": "26", "fill_color": "#ffffff", "track_color": "rgba(255,255,255,0.22)" } },
            { "id": "sp1", "kind": "widget", "widget": "sparkline", "settings": { "items": "3,4,8,9", "accent": "#10b981", "label": "3 runs" } },
            { "id": "tl1", "kind": "widget", "widget": "timeline", "settings": { "items": "#10b981|9:02 AM|Ran via MCP" } },
            { "id": "av1", "kind": "widget", "widget": "avatar", "settings": { "initials": "S", "text": "user@example.com", "body": "via MyGentic" } },
            { "id": "fc1", "kind": "widget", "widget": "filter-chips", "settings": { "items": "All, Published, Draft" } },
            { "id": "bt1", "kind": "widget", "widget": "button", "settings": { "text": "Upgrade", "variant": "white", "icon": "plus", "href": "#upgrade" } }
        ]
    });
    let save_saas = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": saas_doc }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_saas.status(), StatusCode::NO_CONTENT);

    let canvas_page = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wallet-app")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(canvas_page.status(), StatusCode::OK);
    let canvas_html = body_string(canvas_page).await;
    assert!(canvas_html.contains("class=\"ve-canvas-page\""));
    assert!(canvas_html.contains("class=\"ve-lucide\""));
    assert!(canvas_html.contains("ve-btn-white"));
    assert!(canvas_html.contains("href=\"#upgrade\""));
    assert!(
        !canvas_html.contains("style=\""),
        "strict CSP forbids inline style attributes"
    );

    let canvas_css = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/visual/posts/{post_id}/css"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let canvas_css_text = body_string(canvas_css).await;
    assert!(canvas_css_text.contains(".ve-pr1 .ve-progress-fill{background:#ffffff}"));
    assert!(canvas_css_text.contains(".ve-progress-fill.ve-pct-26{width:26%}"));
    assert!(canvas_css_text.contains(".ve-sp1 .ve-spark-bar:nth-child(4){"));
    assert!(
        canvas_css_text.contains(".ve-tl1 .ve-tl-item:nth-child(1) .ve-tl-dot{background:#10b981}")
    );
    assert!(canvas_css_text.contains(".ve-av1 .ve-avatar-circle{"));

    // Mobile horizontal carousel + icon-only button + icon bottom-nav + React Native ScrollView export
    let mobile_doc = serde_json::json!({
        "version": 1,
        "mode": "mobile",
        "layout": "canvas",
        "tokens": { "primary": "#09ca67", "surface": "#1b1b1b", "ink": "#ffffff" },
        "elements": [
            {
                "id": "car1",
                "kind": "container",
                "style": { "desktop": { "display": "flex", "flex_direction": "row", "gap": "12px", "overflow_x": "auto" } },
                "children": [
                    { "id": "fc2", "kind": "widget", "widget": "filter-chips", "settings": { "items": "All, Artist, Album", "variant": "pills" } },
                    { "id": "ib1", "kind": "widget", "widget": "button", "settings": { "text": "", "icon": "chevron-left", "href": "/melody-home" } }
                ]
            },
            { "id": "bn2", "kind": "widget", "widget": "bottom-nav", "settings": { "items": "|/melody-home|home|1\n|/melody-playlist|compass|0" } }
        ]
    });
    let save_mob = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": mobile_doc }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_mob.status(), StatusCode::NO_CONTENT);

    let mob_rn = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/admin/visual/{post_id}/export?format=react-native"
                ))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let mob_rn_code = body_string(mob_rn).await;
    assert!(mob_rn_code.contains("<ScrollView horizontal showsHorizontalScrollIndicator={false}"));
    assert!(mob_rn_code.contains("home"));

    // Pro Interactivity & Data Binding: live search, native <dialog> modal/drawer, responsive sidebar, CMS CPT repeating loop
    rustpress::types::register_type(&pool, "book", "Books", true)
        .await
        .unwrap();
    rustpress::types::add_field(&pool, "book", "writer", "Writer")
        .await
        .unwrap();
    let book_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/types/book")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Dune&slug=dune&body_markdown=Spice+world&status=published&field_writer=Frank+Herbert"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(book_create.status(), StatusCode::SEE_OTHER);

    let pro_doc = serde_json::json!({
        "version": 1,
        "mode": "web",
        "layout": "canvas",
        "elements": [
            {
                "id": "sb1",
                "name": "App Sidebar",
                "kind": "container",
                "settings": { "role": "sidebar" },
                "children": [
                    { "id": "sbt1", "kind": "widget", "widget": "text", "settings": { "text": "Navigation" } }
                ]
            },
            {
                "id": "srch1",
                "kind": "widget",
                "widget": "input",
                "settings": { "text": "", "body": "Search books...", "icon": "search", "kbd": "Ctrl K", "filter_target": "loop1" }
            },
            {
                "id": "openm1",
                "kind": "widget",
                "widget": "button",
                "settings": { "text": "Quick Add", "action": "open-dialog", "target": "dlg1" }
            },
            {
                "id": "dlg1",
                "name": "Create Entry",
                "kind": "container",
                "settings": { "role": "modal" },
                "children": [
                    { "id": "dlgt1", "kind": "widget", "widget": "text", "settings": { "text": "Modal body text" } },
                    { "id": "dlgc1", "kind": "widget", "widget": "button", "settings": { "text": "Done", "action": "close-dialog" } }
                ]
            },
            {
                "id": "loop1",
                "name": "Books Loop",
                "kind": "container",
                "settings": { "collection": "book", "limit": "10" },
                "children": [
                    {
                        "id": "bcard",
                        "kind": "widget",
                        "widget": "card",
                        "settings": {
                            "text": "{{title}}",
                            "body": "By {{field.writer}} — {{excerpt}}",
                            "label": "Read",
                            "href": "{{href}}"
                        }
                    }
                ]
            }
        ]
    });
    let save_pro = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": pro_doc }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_pro.status(), StatusCode::NO_CONTENT);

    let pro_page = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wallet-app")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pro_page.status(), StatusCode::OK);
    let pro_html = body_string(pro_page).await;
    assert!(pro_html.contains("data-sidebar-drawer"));
    assert!(pro_html.contains("data-sidebar-toggle=\"ve-sb-sb1\""));
    assert!(pro_html.contains("type=\"search\""));
    assert!(pro_html.contains("data-live-search=\"loop1\""));
    assert!(pro_html.contains("command=\"show-modal\" commandfor=\"ve-dlg-dlg1\""));
    assert!(pro_html.contains("<dialog class=\"ve-dialog ve-dialog-modal\" id=\"ve-dlg-dlg1\""));
    assert!(
        !pro_html.contains("role=\"dialog\""),
        "native <dialog> must not have redundant role=dialog"
    );
    assert!(pro_html.contains("data-collection=\"book\""));
    assert!(pro_html.contains("Dune"));
    assert!(pro_html.contains("By Frank Herbert"));
    assert!(pro_html.contains("href=\"/book/dune\""));
    let cpt_single = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/book/dune")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cpt_single.status(), StatusCode::OK);
    assert!(body_string(cpt_single).await.contains("Dune"));
    assert!(
        !pro_html.contains("style=\""),
        "strict CSP forbids inline style attributes"
    );

    // React Native TSX export emits native <Modal> + <FlatList> + setActiveModal + item bindings
    let pro_rn = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/admin/visual/{post_id}/export?format=react-native"
                ))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let pro_rn_code = body_string(pro_rn).await;
    assert!(pro_rn_code.contains("Modal,"));
    assert!(pro_rn_code.contains("FlatList,"));
    assert!(
        pro_rn_code
            .contains("const [activeModal, setActiveModal] = useState<string | null>(null);")
    );
    assert!(pro_rn_code.contains("setActiveModal('dlg1')"));
    assert!(pro_rn_code.contains("<Modal visible={activeModal === 'dlg1'}"));
    assert!(pro_rn_code.contains("<FlatList data={collections['book'] ?? []}"));
    assert!(pro_rn_code.contains("{item.title}"));
    assert!(pro_rn_code.contains("{item.fields?.['writer'] ?? ''}"));

    // v2.4.2 Agency Gaps: input width on outer wrapper, filter-chips explicit target, align_items=start, global_chrome on canvas
    let hdr_tpl = serde_json::json!({
        "csrf_token": csrf,
        "name": "Global Agency Header",
        "kind": "header",
        "document": {
            "version": 1,
            "elements": [{ "id": "gh1", "kind": "widget", "widget": "heading", "settings": { "text": "Agency Nav Header", "tag": "h2" } }]
        }
    });
    let save_hdr = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/visual/templates")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(hdr_tpl.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_hdr.status(), StatusCode::NO_CONTENT);
    let hdr_id: i64 =
        sqlx::query_scalar("SELECT id FROM visual_templates WHERE name = 'Global Agency Header'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let assign_hdr = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/visual/assign")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=header&template_id={hdr_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(assign_hdr.status(), StatusCode::SEE_OTHER);

    let gap_doc = serde_json::json!({
        "version": 1,
        "mode": "web",
        "layout": "canvas",
        "settings": { "global_chrome": "yes" },
        "elements": [
            {
                "id": "gwrap",
                "kind": "container",
                "style": { "desktop": { "display": "grid", "align_items": "start" } },
                "children": [
                    { "id": "gsrch", "kind": "widget", "widget": "input", "settings": { "text": "", "body": "Search", "icon": "search" }, "style": { "desktop": { "width": "100%", "max_width": "620px" } } },
                    { "id": "gchip", "kind": "widget", "widget": "filter-chips", "settings": { "items": "All, Tech", "filter_target": "gwrap" } }
                ]
            }
        ]
    });
    let save_gap = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": gap_doc }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_gap.status(), StatusCode::NO_CONTENT);

    let gap_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/wallet-app")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(gap_html.contains("Agency Nav Header"));
    assert!(gap_html.contains("/visual/theme.css"));
    assert!(gap_html.contains("data-filter-target=\"gwrap\""));

    let gap_css = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/visual/posts/{post_id}/css"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(gap_css.contains("align-items:start;"));
    assert!(gap_css.contains(".ve-gsrch{max-width:620px;width:100%;}"));

    // Pro Carousel Container (snap + marquee)
    let car_doc = serde_json::json!({
        "version": 1,
        "mode": "web",
        "layout": "canvas",
        "elements": [
            {
                "id": "pcar",
                "name": "Partners",
                "kind": "container",
                "settings": { "role": "carousel", "carousel_mode": "marquee", "carousel_align": "center", "show_arrows": "no", "show_dots": "no" },
                "children": [
                    { "id": "p1", "kind": "widget", "widget": "text", "settings": { "text": "Highlow" } },
                    { "id": "p2", "kind": "widget", "widget": "text", "settings": { "text": "GlowUP" } }
                ]
            },
            {
                "id": "tcar",
                "name": "Testimonials",
                "kind": "container",
                "settings": { "role": "carousel", "carousel_mode": "center", "slides_per_view": "1", "show_arrows": "yes", "show_dots": "yes", "autoplay_ms": "4500" },
                "children": [
                    { "id": "t1", "kind": "widget", "widget": "text", "settings": { "text": "Quote 1" } },
                    { "id": "t2", "kind": "widget", "widget": "text", "settings": { "text": "Quote 2" } }
                ]
            }
        ]
    });
    let save_car = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": car_doc }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_car.status(), StatusCode::NO_CONTENT);
    let car_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/wallet-app")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(car_html.contains("ve-carousel-marquee"));
    assert!(car_html.contains("ve-marquee-track"));
    assert!(car_html.contains("ve-carousel-center"));
    assert!(car_html.contains("aria-roledescription=\"carousel\""));
    assert!(car_html.contains("data-autoplay=\"4500\""));
    assert!(car_html.contains("ve-carousel-dots"));
    assert!(
        !car_html.contains("style=\""),
        "strict CSP forbids inline style attributes"
    );

    // Phase 2: Dynamic Progress/Avatar interpolation inside Collection Loop + Dynamic Form JSON API
    let dyn_doc = serde_json::json!({
        "version": 1,
        "mode": "web",
        "layout": "canvas",
        "elements": [
            {
                "id": "dynloop",
                "kind": "container",
                "settings": { "collection": "all", "limit": "5" },
                "children": [
                    { "id": "dav", "kind": "widget", "widget": "avatar", "settings": { "text": "{{field.author}}", "body": "{{date}}" } },
                    { "id": "dpr", "kind": "widget", "widget": "progress", "settings": { "number": "78", "fill_color": "#ff7468" } }
                ]
            },
            {
                "id": "cform",
                "kind": "widget",
                "widget": "form",
                "settings": {
                    "form_layout": "grid",
                    "label": "SUBMIT",
                    "body": "We received your inquiry!",
                    "items": "text|First Name|first_name|Jane\nemail|Email|email|jane@akcel.org\nselect:Medical,Technology,Design|Category|category\ntextarea|Message|message|Tell us about your project\ncheckbox|Accept terms|terms"
                }
            }
        ]
    });
    let save_dyn = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": dyn_doc }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_dyn.status(), StatusCode::NO_CONTENT);
    let dyn_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/wallet-app")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(dyn_html.contains("ve-pct-78"));
    assert!(dyn_html.contains("ve-form-grid"));
    assert!(dyn_html.contains("data-ve-form"));
    assert!(dyn_html.contains("<select id=\"ve-cform-2\" name=\"category\" required>"));
    assert!(dyn_html.contains(">SUBMIT</button>"));
    assert!(
        !dyn_html.contains("style=\""),
        "strict CSP forbids inline style attributes"
    );

    let form_json = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/visual/forms")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::ACCEPT, "application/json")
                .body(Body::from(format!(
                    "post_id={post_id}&element_id=cform&first_name=Maya&email=maya%40akcel.org&category=Medical&message=Hello"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(form_json.status(), StatusCode::OK);
    let form_json_body = body_string(form_json).await;
    assert!(form_json_body.contains("\"ok\":true"));

    // Phase 3: Theme Builder Per-Post-Type Single Template (Blank Canvas for CPT `single:book`)
    let book_tpl = serde_json::json!({
        "version": 1,
        "mode": "web",
        "layout": "canvas",
        "elements": [
            { "id": "btitle", "kind": "widget", "widget": "heading", "settings": { "text": "{{title}}", "tag": "h1" } },
            { "id": "bauth", "kind": "widget", "widget": "badge", "settings": { "text": "{{field.writer}}" } },
            { "id": "bbody", "kind": "widget", "widget": "post-content" }
        ]
    });
    let save_book_tpl = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/visual/templates")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({
                        "csrf_token": csrf,
                        "name": "Book Single Canvas",
                        "kind": "single",
                        "document": book_tpl
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_book_tpl.status(), StatusCode::NO_CONTENT);

    let tpl_list_body = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/visual/templates")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let tpl_list: Vec<serde_json::Value> = serde_json::from_str(&tpl_list_body).unwrap();
    let book_tpl_id = tpl_list
        .iter()
        .find(|t| t["name"] == "Book Single Canvas")
        .unwrap()["id"]
        .as_i64()
        .unwrap();

    let assign_book = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/visual/assign")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=single%3Abook&template_id={book_tpl_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(assign_book.status(), StatusCode::SEE_OTHER);

    let dune_canvas = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/book/dune")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dune_canvas.status(), StatusCode::OK);
    let dune_html = body_string(dune_canvas).await;
    assert!(dune_html.contains("class=\"ve-canvas-page\""));
    assert!(dune_html.contains("<h1>Dune</h1>"));
    assert!(dune_html.contains("Frank Herbert"));
    assert!(
        !dune_html.contains("style=\""),
        "strict CSP forbids inline style attributes"
    );

    // v2.6.0: Direct Rusto Studio template editing, renaming, unassigning & deleting + CPT Media Picker UI
    let tpl_editor = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/visual/templates/{book_tpl_id}"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tpl_editor.status(), StatusCode::OK);
    let tpl_editor_html = body_string(tpl_editor).await;
    assert!(tpl_editor_html.contains(&format!(
        "data-doc-url=\"/admin/visual/templates/{book_tpl_id}/document\""
    )));

    let rename_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/templates/{book_tpl_id}/rename"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&name=Renamed+Book+Template"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rename_resp.status(), StatusCode::SEE_OTHER);

    let updated_tpl = serde_json::json!({
        "version": 1,
        "mode": "web",
        "layout": "canvas",
        "elements": [
            { "id": "btitle", "kind": "widget", "widget": "heading", "settings": { "text": "Book: {{title}}", "tag": "h1" } }
        ]
    });
    let save_tpl_doc = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/templates/{book_tpl_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    serde_json::json!({ "csrf_token": csrf, "document": updated_tpl }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_tpl_doc.status(), StatusCode::NO_CONTENT);

    let dune_after = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/book/dune")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(dune_after.contains("<h1>Book: Dune</h1>"));

    let cpt_new_form = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/types/book/new")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(cpt_new_form.contains("id=\"cpt-media-dialog\""));
    assert!(cpt_new_form.contains("data-open-media-picker=\"featured_media_id\""));

    let unassign_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/visual/unassign")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=single%3Abook"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unassign_resp.status(), StatusCode::SEE_OTHER);

    let del_tpl = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/templates/{book_tpl_id}/delete"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_tpl.status(), StatusCode::SEE_OTHER);

    // v2.7.0 Track 1: Live CMS preview-data endpoint returns real collections + activeItem
    let prev_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/visual/preview-data?template_kind=single:book")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prev_resp.status(), StatusCode::OK);
    let prev_json: serde_json::Value = serde_json::from_str(&body_string(prev_resp).await).unwrap();
    assert_eq!(prev_json["activeItem"]["title"], "Dune");
    assert_eq!(prev_json["collections"]["book"][0]["title"], "Dune");

    // v2.7.0 Track 2: Pro Forms settings + Live Pledge auto-increment + CSV export
    let add_raised = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/types/fields")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&type_slug=book&key=raised&label=Raised"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_raised.status(), StatusCode::OK);
    let add_pct = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/types/fields")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&type_slug=book&key=pct&label=Pct"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_pct.status(), StatusCode::OK);

    let dune_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'dune'")
        .fetch_one(&pool)
        .await
        .unwrap();
    rustpress::types::save_meta(&pool, dune_id, "raised", "$ 1,000")
        .await
        .unwrap();
    rustpress::types::save_meta(&pool, dune_id, "pct", "50")
        .await
        .unwrap();

    let pledge_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/visual/pledge")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::ACCEPT, "application/json")
                .body(Body::from(format!(
                    "post_id={dune_id}&donor_name=Ada&donor_email=ada%40example.com&amount=250&note=Go!"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pledge_resp.status(), StatusCode::OK);
    let pledge_json: serde_json::Value =
        serde_json::from_str(&body_string(pledge_resp).await).unwrap();
    assert_eq!(pledge_json["ok"], true);
    assert_eq!(pledge_json["new_raised"], "$ 1,250");
    assert_eq!(pledge_json["new_pct"], 62);

    let csv_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/visual/forms.csv")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(csv_resp.status(), StatusCode::OK);
    let csv_body = body_string(csv_resp).await;
    assert!(csv_body.starts_with("id,post_id,created_at,payload"));
    assert!(csv_body.contains("ada@example.com"));

    // v2.7.0 Track 3: SEO meta + JSON-LD on Blank Canvas + 301 Redirect Manager + .rpkit export/import
    rustpress::seo::save(
        &pool,
        post_id,
        &rustpress::seo::SeoMeta {
            title: "Wallet App Custom SEO Title".into(),
            description: "Fast mobile wallet built in RustPress.".into(),
            og_image: "/uploads/hero.png".into(),
            noindex: false,
        },
    )
    .await
    .unwrap();
    let seo_canvas = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/wallet-app")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(seo_canvas.contains("<title>Wallet App Custom SEO Title"));
    assert!(seo_canvas.contains("application/ld+json"));
    assert!(seo_canvas.contains("Fast mobile wallet built in RustPress."));

    let add_redir = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/redirects")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&source_path=%2Fold-wallet&target_url=%2Fwallet-app&status_code=301"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_redir.status(), StatusCode::SEE_OTHER);

    let hit_redir = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/old-wallet")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hit_redir.status(), StatusCode::MOVED_PERMANENTLY);
    assert_eq!(
        hit_redir.headers().get(header::LOCATION).unwrap(),
        "/wallet-app"
    );

    let kit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/export/kit")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(kit_resp.status(), StatusCode::OK);
    let kit_bytes = kit_resp.into_body().collect().await.unwrap().to_bytes();
    assert!(kit_bytes.starts_with(b"PK"));
    let summary = rustpress::kit::import_kit(&pool, &dir, 1, &kit_bytes)
        .await
        .unwrap();
    assert!(summary.posts >= 2);
    assert!(summary.redirects >= 1);

    // v2.7.4: Built-in Rusto plugin version & name auto-synced from crate metadata
    let plugins_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/plugins")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(plugins_html.contains("Rusto Visual Builder"));
    assert!(plugins_html.contains("v1.5.0"));

    // v2.8.0: Settings -> Database UI & lossless full-schema migration roundtrip
    let db_page = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/database")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(db_page.contains("Database &amp; Migration"));
    assert!(db_page.contains("Migrate SQLite"));

    let clone_db = dir.join("migrated_copy.db");
    let src_rows = rustpress::db_migrate::total_rows(&pool).await.unwrap();
    let report = rustpress::db_migrate::migrate_to_sqlite(&pool, &dir, &clone_db)
        .await
        .unwrap();
    assert_eq!(report.tables_copied, 27);
    assert_eq!(report.rows_copied, src_rows);
    assert!(dir.join("db.json").exists());
    assert!(dir.join("db.prev.json").exists());
    let cloned_pool = rustpress::db_migrate::connect_sqlite_file(&clone_db)
        .await
        .unwrap();
    assert_eq!(
        rustpress::db_migrate::total_rows(&cloned_pool)
            .await
            .unwrap(),
        src_rows
    );
    cloned_pool.close().await;

    // v2.8.1: One-click revert & live engine restart route
    let reverted = rustpress::db_migrate::revert_to_previous(&dir)
        .await
        .unwrap();
    assert_eq!(reverted.engine, "sqlite");

    let restart_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/database/restart")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(restart_resp.status(), StatusCode::OK);
    let restart_html = body_string(restart_resp).await;
    assert!(restart_html.contains("url=/admin/database?restarted=1"));

    let _ = std::fs::remove_dir_all(dir);
}
