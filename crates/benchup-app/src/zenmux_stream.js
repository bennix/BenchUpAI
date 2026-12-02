export async function readChat(url, key, body, receive) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 600000);
  try {
    const response = await fetch(url, {
      method: "POST", redirect: "error", credentials: "omit", signal: controller.signal,
      headers: { Authorization: "Bearer " + key, "Content-Type": "application/json", Accept: "text/event-stream" }, body
    });
    if (!response.ok) throw Error("HTTP " + response.status);
    receive("headers", "");
    const json = response.headers.get("content-type")?.includes("application/json");
    const reader = response.body.getReader(), decoder = new TextDecoder();
    let pending = "", bytes = 0;
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      bytes += value.byteLength;
      if (bytes > 4 * 1024 * 1024) throw Error("Response too large");
      pending += decoder.decode(value, { stream: true });
      if (!json) {
        const lines = pending.split("\n");
        pending = lines.pop();
        for (const line of lines) {
          receive("line", line);
          if (/^data:\s*\[DONE\]\s*$/.test(line)) {
            receive("end", "");
            return;
          }
        }
      }
    }
    pending += decoder.decode();
    if (json) receive("json", pending);
    else { if (pending) receive("line", pending); receive("end", ""); }
  } finally {
    clearTimeout(timer);
    controller.abort();
  }
}
