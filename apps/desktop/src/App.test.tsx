import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import App from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => "Hello from test"),
}));

describe("App", () => {
  it("renders the RXTerm brand", () => {
    render(<App />);
    expect(screen.getByText("RXTerm")).toBeInTheDocument();
    expect(screen.getByText(/foundations \(M0\)/i)).toBeInTheDocument();
  });
});
