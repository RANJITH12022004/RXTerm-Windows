import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles.css";

// Dev/test only — Vite drops this branch from production builds.
if (import.meta.env.DEV || import.meta.env.MODE === "test") {
  void import("./test/m1/installTestHooks").then(({ installTestHooks }) => {
    installTestHooks();
  });
}

const root = document.getElementById("root");
if (!root) {
  throw new Error("RXTerm root element missing");
}

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
