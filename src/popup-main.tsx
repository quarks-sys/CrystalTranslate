import React from "react";
import ReactDOM from "react-dom/client";
import "./styles/tokens.css";
import "./styles/animations.css";
import { PopupApp } from "./components/popup/PopupApp";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <PopupApp />
  </React.StrictMode>
);
