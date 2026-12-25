import { FormEvent, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { reportCiFrontendReadyAfterPaint } from "./ciReady";

export default function App() {
  const [name, setName] = useState("");
  const [message, setMessage] = useState("RXTerm V2 foundations (M0)");

  useEffect(() => reportCiFrontendReadyAfterPaint(), []);

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const result = await invoke<string>("greet", { name });
    setMessage(result);
  }

  return (
    <main className="shell">
      <header className="brand">
        <p className="wordmark">RXTerm</p>
        <p className="tagline">Terminal core coming in M1</p>
      </header>

      <form className="smoke" onSubmit={onSubmit}>
        <label htmlFor="greet-input">Smoke check</label>
        <div className="row">
          <input
            id="greet-input"
            value={name}
            onChange={(event) => setName(event.currentTarget.value)}
            placeholder="Your name"
            autoComplete="off"
          />
          <button type="submit">Greet</button>
        </div>
      </form>

      <p className="status" role="status" aria-live="polite">
        {message}
      </p>
    </main>
  );
}
