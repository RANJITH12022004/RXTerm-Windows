import { FormEvent, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { detectPlatform } from "./keybindings/defaults";
import { resolveTheme, DEFAULT_THEME_MODE } from "./themes/resolveTheme";
import { TESTIDS } from "./test/m1/testids";

export default function App() {
  const [name, setName] = useState("");
  const [message, setMessage] = useState("RXTerm V2 foundations (M0)");
  const os = detectPlatform();
  const theme = resolveTheme(DEFAULT_THEME_MODE, true);

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const result = await invoke<string>("greet", { name });
    setMessage(result);
  }

  return (
    <main
      className="shell"
      data-testid={TESTIDS.app}
      data-theme={theme.scheme}
      data-os={os}
    >
      <header className="brand" data-testid={TESTIDS.titleBar}>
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

      <p className="status" role="status" aria-live="polite" data-testid={TESTIDS.statusBar}>
        {message}
      </p>
    </main>
  );
}
