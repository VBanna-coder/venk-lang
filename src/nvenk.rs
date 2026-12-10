use crate::interp::{Interp, Signal, R};
use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{accept, connect, Message, WebSocket};

struct WsServer {
    listener: TcpListener,
    clients: HashMap<i32, WebSocket<TcpStream>>,
    next_client_id: i32,
}

thread_local! {
    static WS_CLIENTS: RefCell<HashMap<i32, WebSocket<MaybeTlsStream<TcpStream>>>> = RefCell::new(HashMap::new());
    static WS_SERVERS: RefCell<HashMap<i32, WsServer>> = RefCell::new(HashMap::new());
}

static NEXT_NET_ID: AtomicI32 = AtomicI32::new(1);

fn set_stream_nonblocking(stream: &MaybeTlsStream<TcpStream>) {
    if let MaybeTlsStream::Plain(s) = stream {
        let _ = s.set_nonblocking(true);
    }
}

impl Interp {
    pub(crate) fn call_nvenk(&mut self, name: &str, mut args: Vec<Value>) -> R {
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
                    other => return Err(Signal::Runtime(format!("{}: ожидался int, получен {}", $name, other.type_name()))),
                }
            };
        }

        match name {
            // ==========================================
            // 1. WEBSOCKET КЛИЕНТ (ws://...)
            // ==========================================
            "nvenk_ws_connect" => {
                let url = s!(args.remove(0), name);
                match connect(url.as_str()) {
                    Ok((socket, _)) => {
                        set_stream_nonblocking(socket.get_ref());
                        let id = NEXT_NET_ID.fetch_add(1, Ordering::SeqCst);
                        WS_CLIENTS.with(|c| { c.borrow_mut().insert(id, socket); });
                        Ok(Value::res_ok(Value::Int(id as i64)))
                    }
                    Err(e) => Ok(Value::res_err(Value::str(e.to_string()))),
                }
            }
            "nvenk_ws_send" => {
                let id = int!(args.remove(0), name);
                let msg = s!(args.remove(0), name);
                WS_CLIENTS.with(|c| {
                    if let Some(ws) = c.borrow_mut().get_mut(&id) {
                        match ws.send(Message::Text((*msg).clone())) {
                            Ok(_) => Ok(Value::Bool(true)),
                            Err(_) => Ok(Value::Bool(false)),
                        }
                    } else {
                        Err(Signal::Runtime("nvenk: ws клиент не найден".into()))
                    }
                })
            }
            "nvenk_ws_recv" => {
                let id = int!(args.remove(0), name);
                WS_CLIENTS.with(|c| {
                    if let Some(ws) = c.borrow_mut().get_mut(&id) {
                        match ws.read() {
                            Ok(Message::Text(txt)) => Ok(Value::opt_some(Value::str(txt))),
                            Ok(Message::Binary(bin)) => Ok(Value::opt_some(Value::str(String::from_utf8_lossy(&bin).into_owned()))),
                            _ => Ok(Value::opt_none()),
                        }
                    } else {
                        Ok(Value::opt_none())
                    }
                })
            }
            "nvenk_ws_close" => {
                let id = int!(args.remove(0), name);
                WS_CLIENTS.with(|c| {
                    if let Some(mut ws) = c.borrow_mut().remove(&id) {
                        let _ = ws.close(None);
                    }
                });
                Ok(Value::Null)
            }

            // ==========================================
            // 2. WEBSOCKET СЕРВЕР (Мультиплеер)
            // ==========================================
            "nvenk_ws_server_start" => {
                let addr = s!(args.remove(0), name);
                match TcpListener::bind(addr.as_str()) {
                    Ok(listener) => {
                        let _ = listener.set_nonblocking(true);
                        let id = NEXT_NET_ID.fetch_add(1, Ordering::SeqCst);
                        WS_SERVERS.with(|s| {
                            s.borrow_mut().insert(id, WsServer {
                                listener,
                                clients: HashMap::new(),
                                next_client_id: 1,
                            });
                        });
                        Ok(Value::res_ok(Value::Int(id as i64)))
                    }
                    Err(e) => Ok(Value::res_err(Value::str(e.to_string()))),
                }
            }
            "nvenk_ws_server_poll" => {
                let id = int!(args.remove(0), name);
                let mut events: Vec<Value> = Vec::new();
                WS_SERVERS.with(|s| {
                    if let Some(srv) = s.borrow_mut().get_mut(&id) {
                        while let Ok((stream, _)) = srv.listener.accept() {
                            let _ = stream.set_nonblocking(false);
                            if let Ok(ws) = accept(stream) {
                                let _ = ws.get_ref().set_nonblocking(true);
                                let cid = srv.next_client_id;
                                srv.next_client_id += 1;
                                srv.clients.insert(cid, ws);
                                events.push(Value::Tuple(Rc::new(vec![
                                    Value::Int(cid as i64),
                                    Value::str("connect"),
                                ])));
                            }
                        }
                        let mut disconnected = Vec::new();
                        for (&cid, ws) in srv.clients.iter_mut() {
                            loop {
                                match ws.read() {
                                    Ok(Message::Text(txt)) => {
                                        events.push(Value::Tuple(Rc::new(vec![
                                            Value::Int(cid as i64),
                                            Value::str(txt),
                                        ])));
                                    }
                                    Ok(Message::Close(_)) => {
                                        disconnected.push(cid);
                                        break;
                                    }
                                    Err(tungstenite::Error::Io(ref e)) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                                    Err(_) => { disconnected.push(cid); break; }
                                    _ => {}
                                }
                            }
                        }
                        for cid in disconnected {
                            srv.clients.remove(&cid);
                            events.push(Value::Tuple(Rc::new(vec![
                                Value::Int(cid as i64),
                                Value::str("disconnect"),
                            ])));
                        }
                    }
                });
                Ok(Value::arr(events))
            }
            "nvenk_ws_server_send" => {
                let srv_id = int!(args.remove(0), name);
                let client_id = int!(args.remove(0), name);
                let msg = s!(args.remove(0), name);
                WS_SERVERS.with(|s| {
                    if let Some(srv) = s.borrow_mut().get_mut(&srv_id) {
                        if let Some(ws) = srv.clients.get_mut(&client_id) {
                            let _ = ws.send(Message::Text((*msg).clone()));
                        }
                    }
                });
                Ok(Value::Null)
            }
            "nvenk_ws_server_broadcast" => {
                let srv_id = int!(args.remove(0), name);
                let msg = s!(args.remove(0), name);
                WS_SERVERS.with(|s| {
                    if let Some(srv) = s.borrow_mut().get_mut(&srv_id) {
                        for ws in srv.clients.values_mut() {
                            let _ = ws.send(Message::Text((*msg).clone()));
                        }
                    }
                });
                Ok(Value::Null)
            }

            // ==========================================
            // 3. HTTP ВЕБ-СЕРВЕР (Для сайтов на Venk)
            // ==========================================
            "nvenk_http_serve_html" => {
                let addr = s!(args.remove(0), name);
                let html = s!(args.remove(0), name);
                let listener = TcpListener::bind(addr.as_str())
                    .map_err(|e| Signal::Runtime(format!("http_serve_html: {}", e)))?;
                for stream in listener.incoming().flatten() {
                    let mut s = stream;
                    let mut buf = [0u8; 1024];
                    let _ = s.read(&mut buf);
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
                        html.len(),
                        html
                    );
                    let _ = s.write_all(resp.as_bytes());
                }
                Ok(Value::Null)
            }

            other => Err(Signal::Runtime(format!("nvenk '{}' не реализован", other))),
        }
    }
}
