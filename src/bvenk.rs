use crate::interp::{Interp, Signal, R};
use crate::value::*;
use raylib::ffi;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};

#[cfg(target_os = "windows")]
use webview2_com::Microsoft::Web::WebView2::Win32::*;
#[cfg(target_os = "windows")]
use webview2_com::*;
#[cfg(target_os = "windows")]
use windows::core::{PCWSTR, PWSTR};
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::{HWND, RECT};
#[cfg(target_os = "windows")]
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

struct BrowserTab {
    url: String,
    #[cfg(target_os = "windows")]
    controller: Option<ICoreWebView2Controller>,
    #[cfg(target_os = "windows")]
    webview: Option<ICoreWebView2>,
}

thread_local! {
    static BROWSERS: RefCell<HashMap<i32, BrowserTab>> = RefCell::new(HashMap::new());
    static TAB_ORDER: RefCell<Vec<i32>> = RefCell::new(Vec::new());
    static ACTIVE_TAB: RefCell<i32> = RefCell::new(0);
    static URL_INPUT_BUFFER: RefCell<String> = RefCell::new(String::from("https://vbanna-coder.github.io/venk-lang/"));
}

static NEXT_BROWSER_ID: AtomicI32 = AtomicI32::new(1);

impl Interp {
    pub(crate) fn call_bvenk(&mut self, name: &str, mut args: Vec<Value>) -> R {
        macro_rules! s {
            ($v:expr, $name:expr) => {
                match $v {
                    Value::Str(s) => s,
                    other => return Err(Signal::Runtime(format!("{}: ожидалась строка, получен {}", $name, other.type_name()))),
                }
            };
        }
        macro_rules! int {
            ($v:expr, $name:expr) => {
                match $v {
                    Value::Int(n) => n as i32,
                    Value::Float(f) => f as i32,
                    other => return Err(Signal::Runtime(format!("{}: ожидалось число, получен {}", $name, other.type_name()))),
                }
            };
        }

        match name {
            // ==========================================
            // 1. СОЗДАНИЕ И УПРАВЛЕНИЕ WEBVIEW2
            // ==========================================
            "bvenk_create" => {
                let url = s!(args.remove(0), name);
                let top_offset = if !args.is_empty() { int!(args.remove(0), name) } else { 90 };
                let id = NEXT_BROWSER_ID.fetch_add(1, Ordering::SeqCst);

                URL_INPUT_BUFFER.with(|b| *b.borrow_mut() = (*url).clone());

                #[cfg(target_os = "windows")]
                {
                    let hwnd_raw = unsafe { ffi::GetWindowHandle() };
                    if hwnd_raw.is_null() {
                        return Err(Signal::Runtime("bvenk_create: сначала вызовите init_window()!".into()));
                    }
                    let hwnd = HWND(hwnd_raw);

                    unsafe {
                        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    }

                    let url_clone = (*url).clone();
                    let w = unsafe { ffi::GetScreenWidth() };
                    let h = unsafe { ffi::GetScreenHeight() };

                    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
                        Box::new(move |environment_created_handler| unsafe {
                            CreateCoreWebView2Environment(&environment_created_handler)
                                .map_err(webview2_com::Error::WindowsError)
                        }),
                        Box::new(move |error_code, environment| {
                            error_code?;
                            let env = environment.ok_or_else(|| {
                                windows::core::Error::from(windows::Win32::Foundation::E_POINTER)
                            })?;
                            let url_inner = url_clone.clone();

                            CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                                Box::new(move |controller_created_handler| unsafe {
                                    env.CreateCoreWebView2Controller(hwnd, &controller_created_handler)
                                        .map_err(webview2_com::Error::WindowsError)
                                }),
                                Box::new(move |error_code, controller| {
                                    error_code?;
                                    if let Some(ctrl) = controller {
                                        let bounds = RECT {
                                            left: 0,
                                            top: top_offset,
                                            right: w,
                                            bottom: h,
                                        };
                                        unsafe {
                                            let _ = ctrl.SetBounds(bounds);
                                            let _ = ctrl.SetIsVisible(true);
                                        }

                                        if let Ok(wv) = unsafe { ctrl.CoreWebView2() } {
                                            let wide_url: Vec<u16> = url_inner
                                                .encode_utf16()
                                                .chain(std::iter::once(0))
                                                .collect();
                                            unsafe {
                                                let _ = wv.Navigate(PCWSTR(wide_url.as_ptr()));
                                            }
                                            BROWSERS.with(|b| {
                                                b.borrow_mut().insert(
                                                    id,
                                                    BrowserTab {
                                                        url: url_inner,
                                                        controller: Some(ctrl),
                                                        webview: Some(wv),
                                                    },
                                                );
                                            });
                                        }
                                    }
                                    Ok(())
                                }),
                            )
                            .map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
                        }),
                    )
                    .map_err(|e| Signal::Runtime(format!("WebView2 Init Error: {:?}", e)))?;
                }

                TAB_ORDER.with(|t| t.borrow_mut().push(id));
                ACTIVE_TAB.with(|a| *a.borrow_mut() = id);
                BROWSERS.with(|b| {
                    for (&other_id, tab) in b.borrow().iter() {
                        if other_id != id {
                            #[cfg(target_os = "windows")]
                            if let Some(ctrl) = &tab.controller {
                                unsafe {
                                    let _ = ctrl.SetIsVisible(false);
                                }
                            }
                        }
                    }
                });

                Ok(Value::Int(id as i64))
            }

            "bvenk_navigate" => {
                let id = int!(args.remove(0), name);
                let mut url = (*s!(args.remove(0), name)).clone();
                if !url.starts_with("http://") && !url.starts_with("https://") && !url.starts_with("file://") {
                    url = format!("https://{}", url);
                }
                URL_INPUT_BUFFER.with(|b| *b.borrow_mut() = url.clone());

                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow_mut().get_mut(&id) {
                        tab.url = url.clone();
                        #[cfg(target_os = "windows")]
                        if let Some(wv) = &tab.webview {
                            let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
                            unsafe {
                                let _ = wv.Navigate(PCWSTR(wide.as_ptr()));
                            }
                        }
                    }
                });
                Ok(Value::Null)
            }

            "bvenk_load_html" => {
                let id = int!(args.remove(0), name);
                let html = s!(args.remove(0), name);
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow_mut().get_mut(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(wv) = &tab.webview {
                            let wide: Vec<u16> = html.encode_utf16().chain(std::iter::once(0)).collect();
                            unsafe {
                                let _ = wv.NavigateToString(PCWSTR(wide.as_ptr()));
                            }
                        }
                    }
                });
                Ok(Value::Null)
            }

            "bvenk_eval_js" => {
                let id = int!(args.remove(0), name);
                let js = s!(args.remove(0), name);
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow().get(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(wv) = &tab.webview {
                            let wide: Vec<u16> = js.encode_utf16().chain(std::iter::once(0)).collect();
                            unsafe {
                                let _ = wv.ExecuteScript(PCWSTR(wide.as_ptr()), None);
                            }
                        }
                    }
                });
                Ok(Value::Null)
            }
            "bvenk_back" => {
                let id = int!(args.remove(0), name);
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow().get(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(wv) = &tab.webview {
                            unsafe { let _ = wv.GoBack(); }
                        }
                    }
                });
                Ok(Value::Null)
            }

            "bvenk_forward" => {
                let id = int!(args.remove(0), name);
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow().get(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(wv) = &tab.webview {
                            unsafe { let _ = wv.GoForward(); }
                        }
                    }
                });
                Ok(Value::Null)
            }

            "bvenk_reload" => {
                let id = int!(args.remove(0), name);
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow().get(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(wv) = &tab.webview {
                            unsafe { let _ = wv.Reload(); }
                        }
                    }
                });
                Ok(Value::Null)
            }

            "bvenk_close" => {
                let id = int!(args.remove(0), name);
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow_mut().remove(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(ctrl) = &tab.controller {
                            unsafe { let _ = ctrl.Close(); }
                        }
                    }
                });
                TAB_ORDER.with(|t| {
                    let mut list = t.borrow_mut();
                    list.retain(|&x| x != id);
                    ACTIVE_TAB.with(|a| {
                        let mut act = a.borrow_mut();
                        if *act == id {
                            *act = list.last().copied().unwrap_or(0);
                        }
                    });
                });
                Ok(Value::Null)
            }

            "bvenk_set_visible" => {
                let id = int!(args.remove(0), name);
                let vis = args.remove(0).is_truthy();
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow().get(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(ctrl) = &tab.controller {
                            unsafe { let _ = ctrl.SetIsVisible(vis); }
                        }
                    }
                });
                Ok(Value::Null)
            }

            "bvenk_resize" => {
                let id = int!(args.remove(0), name);
                let x = int!(args.remove(0), name);
                let y = int!(args.remove(0), name);
                let w = int!(args.remove(0), name);
                let h = int!(args.remove(0), name);
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow().get(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(ctrl) = &tab.controller {
                            let bounds = RECT { left: x, top: y, right: x + w, bottom: y + h };
                            unsafe { let _ = ctrl.SetBounds(bounds); }
                        }
                    }
                });
                Ok(Value::Null)
            }

            "bvenk_get_url" => {
                let id = int!(args.remove(0), name);
                let mut current = String::new();
                BROWSERS.with(|b| {
                    if let Some(tab) = b.borrow().get(&id) {
                        #[cfg(target_os = "windows")]
                        if let Some(wv) = &tab.webview {
                            let mut uri = PWSTR::null();
                            if unsafe { wv.Source(&mut uri) }.is_ok() && !uri.is_null() {
                                current = unsafe { uri.to_string().unwrap_or_default() };
                            }
                        }
                        if current.is_empty() {
                            current = tab.url.clone();
                        }
                    }
                });
                Ok(Value::str(current))
            }

            // ==========================================
            // 2. ИНТЕРФЕЙС БРАУЗЕРА С ВКЛАДКАМИ НА RAYLIB
            // ==========================================
            "bvenk_draw_browser_ui" => {
                if !args.is_empty() {
                    let init_id = int!(args.remove(0), name);
                    TAB_ORDER.with(|t| {
                        if t.borrow().is_empty() && init_id > 0 {
                            t.borrow_mut().push(init_id);
                            ACTIVE_TAB.with(|a| *a.borrow_mut() = init_id);
                        }
                    });
                }

                let w = unsafe { ffi::GetScreenWidth() } as f32;
                let h = unsafe { ffi::GetScreenHeight() } as f32;
                let tabs_h = 34.0;
                let nav_h = 56.0;
                let total_top = tabs_h + nav_h;

                let tabs = TAB_ORDER.with(|t| t.borrow().clone());
                let mut active_id = ACTIVE_TAB.with(|a| *a.borrow());
                if !tabs.contains(&active_id) {
                    active_id = tabs.first().copied().unwrap_or(0);
                    ACTIVE_TAB.with(|a| *a.borrow_mut() = active_id);
                }

                // Полоса вкладок
                crate::gfx::Gfx::draw_rectangle(0.0, 0.0, w, tabs_h, 20, 21, 24);
                let (mx, my) = crate::gfx::Gfx::get_mouse_position();
                let clicked = crate::gfx::Gfx::is_mouse_button_pressed();

                let tab_w = ((w - 50.0) / (tabs.len().max(1) as f32)).min(180.0).max(80.0);
                let mut tab_to_select: Option<i32> = None;
                let mut tab_to_close: Option<i32> = None;

                for (idx, &tid) in tabs.iter().enumerate() {
                    let tx = 6.0 + (idx as f32) * (tab_w + 4.0);
                    let ty = 4.0;
                    let th = tabs_h - 4.0;
                    let is_active = tid == active_id;

                    let hover = mx >= tx && mx <= tx + tab_w && my >= ty && my <= ty + th;
                    let (r, g, b) = if is_active {
                        (32, 33, 36)
                    } else if hover {
                        (45, 46, 50)
                    } else {
                        (26, 27, 30)
                    };

                    crate::gfx::Gfx::draw_rect_rounded(tx, ty, tab_w, th, 0.25, r, g, b);

                    let title = BROWSERS.with(|br| {
                        br.borrow().get(&tid).map(|t| {
                            let clean = t.url.trim_start_matches("https://").trim_start_matches("http://");
                            clean.chars().take(16).collect::<String>()
                        }).unwrap_or_else(|| format!("Tab {}", tid))
                    });
                    crate::gfx::Gfx::draw_text(&title, tx + 10.0, ty + 7.0, 14.0, 220, 222, 225);

                    let cx = tx + tab_w - 20.0;
                    let cy = ty + 6.0;
                    let close_hover = mx >= cx && mx <= cx + 16.0 && my >= cy && my <= cy + 16.0;
                    if close_hover {
                        crate::gfx::Gfx::draw_rect_rounded(cx, cy, 16.0, 16.0, 0.3, 200, 60, 60);
                    }
                    crate::gfx::Gfx::draw_text("x", cx + 4.0, cy + 1.0, 14.0, 200, 200, 200);

                    if clicked && hover {
                        if close_hover {
                            tab_to_close = Some(tid);
                        } else {
                            tab_to_select = Some(tid);
                        }
                    }
                }

                let plus_x = 6.0 + (tabs.len() as f32) * (tab_w + 4.0);
                if draw_nav_btn(plus_x, 4.0, 28.0, 26.0, "+") {
                    let _ = self.call_bvenk("bvenk_create", vec![
                        Value::str("https://vbanna-coder.github.io/venk-lang/"),
                        Value::Int(total_top as i64),
                    ]);
                }

                if let Some(new_id) = tab_to_select {
                    active_id = new_id;
                    ACTIVE_TAB.with(|a| *a.borrow_mut() = new_id);
                    BROWSERS.with(|b| {
                        if let Some(tab) = b.borrow().get(&new_id) {
                            URL_INPUT_BUFFER.with(|buf| *buf.borrow_mut() = tab.url.clone());
                        }
                    });
                }

                if let Some(close_id) = tab_to_close {
                    let _ = self.call_bvenk("bvenk_close", vec![Value::Int(close_id as i64)]);
                    active_id = ACTIVE_TAB.with(|a| *a.borrow());
                }

                BROWSERS.with(|b| {
                    for (&tid, tab) in b.borrow().iter() {
                        #[cfg(target_os = "windows")]
                        if let Some(ctrl) = &tab.controller {
                            let is_vis = tid == active_id;
                            unsafe {
                                let _ = ctrl.SetIsVisible(is_vis);
                                if is_vis {
                                    let bounds = RECT {
                                        left: 0,
                                        top: total_top as i32,
                                        right: w as i32,
                                        bottom: h as i32,
                                    };
                                    let _ = ctrl.SetBounds(bounds);
                                }
                            }
                        }
                    }
                });

                // Панель навигации
                let nav_y = tabs_h;
                crate::gfx::Gfx::draw_rectangle(0.0, nav_y, w, nav_h, 32, 33, 36);
                crate::gfx::Gfx::draw_line(0.0, total_top, w, total_top, 1.0, 60, 64, 67);

                if draw_nav_btn(10.0, nav_y + 10.0, 36.0, 36.0, "<") {
                    let _ = self.call_bvenk("bvenk_back", vec![Value::Int(active_id as i64)]);
                }
                if draw_nav_btn(52.0, nav_y + 10.0, 36.0, 36.0, ">") {
                    let _ = self.call_bvenk("bvenk_forward", vec![Value::Int(active_id as i64)]);
                }
                if draw_nav_btn(94.0, nav_y + 10.0, 36.0, 36.0, "R") {
                    let _ = self.call_bvenk("bvenk_reload", vec![Value::Int(active_id as i64)]);
                }

                let input_x = 140.0;
                let input_w = (w - 230.0).max(100.0);
                crate::gfx::Gfx::draw_rect_rounded(input_x, nav_y + 10.0, input_w, 36.0, 0.4, 24, 25, 28);
                crate::gfx::Gfx::draw_rect_lines(input_x, nav_y + 10.0, input_w, 36.0, 1.0, 95, 99, 104);

                let ch = crate::gfx::Gfx::get_char_pressed();
                if !ch.is_empty() {
                    URL_INPUT_BUFFER.with(|buf| buf.borrow_mut().push_str(&ch));
                }
                if crate::gfx::Gfx::is_key_pressed("BACKSPACE") {
                    URL_INPUT_BUFFER.with(|buf| { buf.borrow_mut().pop(); });
                }
                if crate::gfx::Gfx::is_key_down("CTRL") && crate::gfx::Gfx::is_key_pressed("V") {
                    let clip = crate::gfx::Gfx::get_clipboard();
                    URL_INPUT_BUFFER.with(|buf| buf.borrow_mut().push_str(&clip));
                }

                let current_url = URL_INPUT_BUFFER.with(|buf| buf.borrow().clone());
                crate::gfx::Gfx::draw_text(&current_url, input_x + 12.0, nav_y + 19.0, 18.0, 232, 234, 237);

                let go_clicked = draw_nav_btn(input_x + input_w + 10.0, nav_y + 10.0, 70.0, 36.0, "GO");
                let enter_pressed = crate::gfx::Gfx::is_key_pressed("ENTER");

                if go_clicked || enter_pressed {
                    let target = URL_INPUT_BUFFER.with(|buf| buf.borrow().clone());
                    let _ = self.call_bvenk("bvenk_navigate", vec![Value::Int(active_id as i64), Value::str(target)]);
                }

                Ok(Value::Int(active_id as i64))
            }

            other => Err(Signal::Runtime(format!("bvenk '{}' не реализован", other))),
        }
    }
}

fn draw_nav_btn(x: f32, y: f32, w: f32, h: f32, label: &str) -> bool {
    let (mx, my) = crate::gfx::Gfx::get_mouse_position();
    let hover = mx >= x && mx <= x + w && my >= y && my <= y + h;
    let (r, g, b) = if hover { (60, 64, 67) } else { (41, 42, 45) };

    crate::gfx::Gfx::draw_rect_rounded(x, y, w, h, 0.3, r, g, b);
    let tw = crate::gfx::Gfx::measure_text(label, 18.0) as f32;
    crate::gfx::Gfx::draw_text(label, x + (w - tw) / 2.0, y + (h - 18.0) / 2.0, 18.0, 232, 234, 237);

    hover && crate::gfx::Gfx::is_mouse_button_pressed()
}
