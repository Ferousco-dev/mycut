import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import icons from "./icons.svg?raw";
import { App } from "./App";
import "./styles.css";

document.body.insertAdjacentHTML("afterbegin", icons);

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(<StrictMode><App /></StrictMode>);
}
