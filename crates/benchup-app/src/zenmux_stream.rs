use super::*;
use std::sync::mpsc::Sender;

pub(super) enum Event {
    Headers,
    Activity,
    Delta(String),
    Finished,
}
type Message = Result<Event, String>;

#[derive(Default)]
struct Decoder {
    data: String,
    completed: bool,
    stopped: bool,
    bytes: usize,
}
impl Decoder {
    fn line(
        &mut self,
        line: &str,
        send: &mut impl FnMut(Event) -> Result<(), String>,
    ) -> Result<(), String> {
        self.bytes += line.len();
        if self.bytes > 4 * 1024 * 1024 {
            return Err(tr!("ai.invalid").into());
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.starts_with(':') {
            send(Event::Activity)?;
        } else if let Some(data) = line.strip_prefix("data:") {
            if !self.data.is_empty() {
                self.data.push('\n');
            }
            self.data.push_str(data.strip_prefix(' ').unwrap_or(data));
        } else if line.is_empty() && !self.data.is_empty() {
            let data = std::mem::take(&mut self.data);
            if data.trim() == "[DONE]" {
                self.completed = true;
                return Ok(());
            }
            let value: Value = serde_json::from_str(&data).map_err(|_| tr!("ai.invalid"))?;
            if value.get("error").is_some() {
                return Err(tr!("ai.network").into());
            }
            if let Some(text) = value
                .pointer("/choices/0/delta/content")
                .and_then(Value::as_str)
            {
                if !text.is_empty() {
                    send(Event::Delta(text.into()))?;
                } else {
                    send(Event::Activity)?;
                }
            } else {
                send(Event::Activity)?;
            }
            if let Some(reason) = value
                .pointer("/choices/0/finish_reason")
                .and_then(Value::as_str)
            {
                if reason != "stop" {
                    return Err(tr!("ai.incomplete").into());
                }
                self.stopped = true;
            }
        }
        Ok(())
    }
    fn end(&mut self, send: &mut impl FnMut(Event) -> Result<(), String>) -> Result<(), String> {
        self.line("", send)?;
        if !self.completed && !self.stopped {
            return Err(tr!("ai.incomplete").into());
        }
        Ok(())
    }
}
fn emit(tx: &Sender<Message>, ctx: &egui::Context, event: Event) -> Result<(), String> {
    tx.send(Ok(event)).map_err(|_| String::new())?;
    ctx.request_repaint();
    Ok(())
}
fn full(body: &str, send: &mut impl FnMut(Event) -> Result<(), String>) -> Result<(), String> {
    let value: Value = serde_json::from_str(body).map_err(|_| tr!("ai.invalid"))?;
    if value
        .pointer("/choices/0/finish_reason")
        .and_then(Value::as_str)
        .is_some_and(|r| r != "stop")
    {
        return Err(tr!("ai.incomplete").into());
    }
    send(Event::Delta(
        value
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or(tr!("ai.invalid"))?
            .into(),
    ))
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(module = "/src/zenmux_stream.js")]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(catch,js_name=readChat)]
    async fn read_chat(
        url: &str,
        key: &str,
        body: &str,
        callback: &js_sys::Function,
    ) -> Result<(), wasm_bindgen::JsValue>;
}
pub(super) fn request(key: String, body: String, ctx: egui::Context) -> Receiver<Message> {
    let (tx, rx) = mpsc::channel();
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader, Read};
        let result = (|| {
            // Re-read proxy settings for every prompt, including after a network switch.
            let client = reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(std::time::Duration::from_secs(20))
                .timeout(std::time::Duration::from_secs(600))
                .build()
                .map_err(|_| tr!("ai.network"))?;
            let response = client
                .post(ENDPOINT)
                .bearer_auth(key)
                .header("Content-Type", "application/json")
                .header("Accept", "text/event-stream")
                .body(body)
                .send()
                .map_err(|e| if e.is_timeout() { tr!("ai.request_timeout") } else { tr!("ai.network") })?;
            if !response.status().is_success() {
                return Err(format!("HTTP {}", response.status().as_u16()));
            }
            emit(&tx, &ctx, Event::Headers)?;
            const LIMIT: u64 = 4 * 1024 * 1024;
            let mut send = |e| emit(&tx, &ctx, e);
            if response
                .headers()
                .get("content-type")
                .and_then(|h| h.to_str().ok())
                .unwrap_or("")
                .contains("application/json")
            {
                let mut raw = String::new();
                response.take(LIMIT + 1).read_to_string(&mut raw)
                    .map_err(|_| tr!("ai.network"))?;
                if raw.len() as u64 > LIMIT {
                    return Err(tr!("ai.invalid").into());
                }
                return full(&raw, &mut send);
            }
            let mut decoder = Decoder::default();
            for line in BufReader::new(response.take(LIMIT + 1)).lines() {
                decoder.line(&line.map_err(|_| tr!("ai.network"))?, &mut send)?;
                if decoder.completed {
                    break;
                }
            }
            decoder.end(&mut send)
        })();
        let _ = tx.send(result.map(|()| Event::Finished));
        ctx.request_repaint();
    });
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        use wasm_bindgen::{JsCast, closure::Closure};
        let notify = ctx.clone();
        let sender = tx.clone();
        let mut decoder = Decoder::default();
        let callback = Closure::wrap(Box::new(
            move |kind: String, value: String| -> Result<(), wasm_bindgen::JsValue> {
                let mut send = |e| emit(&sender, &notify, e);
                match kind.as_str() {
                    "headers" => send(Event::Headers),
                    "json" => full(&value, &mut send),
                    "end" => decoder.end(&mut send),
                    _ => decoder.line(&value, &mut send),
                }
                .map_err(Into::into)
            },
        )
            as Box<dyn FnMut(String, String) -> Result<(), wasm_bindgen::JsValue>>);
        let result = read_chat(ENDPOINT, &key, &body, callback.as_ref().unchecked_ref())
            .await
            .map_err(|e| {
                e.as_string()
                    .or_else(|| {
                        js_sys::Reflect::get(&e, &"message".into())
                            .ok()?
                            .as_string()
                            .filter(|s| s.starts_with("HTTP "))
                    })
                    .unwrap_or_else(|| tr!("ai.network").into())
            });
        let _ = tx.send(result.map(|()| Event::Finished));
        ctx.request_repaint();
    });
    rx
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heartbeats_and_non_text_chunks_signal_activity() {
        let mut decoder = Decoder::default();
        let mut events = Vec::new();
        for line in [": keep-alive", r#"data: {"choices":[{"delta":{"reasoning_content":"..."}}]}"#, ""] {
            decoder.line(line, &mut |e| { events.push(e); Ok(()) }).unwrap();
        }
        assert!(matches!(events.as_slice(), [Event::Activity, Event::Activity]));
        assert!(!decoder.completed);
    }

    #[test]
    fn deltas_arrive_before_completion_and_truncated_streams_fail() {
        let mut d = Decoder::default();
        let mut text = String::new();
        let mut send = |e| {
            if let Event::Delta(delta) = e {
                text += &delta;
            }
            Ok(())
        };
        d.line(
            "data: {\"choices\":[{\"delta\":{\"content\":\"面积\"}}]}\r",
            &mut send,
        )
        .unwrap();
        d.line("", &mut send).unwrap();
        assert_eq!(text, "面积");
        assert!(d.end(&mut |_| Ok(())).is_err());
        d.line("data: [DONE]", &mut |_| Ok(())).unwrap();
        d.end(&mut |_| Ok(())).unwrap();
    }
}
