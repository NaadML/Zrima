import type { Metadata } from "next";
import Link from "next/link";
import type { ReactNode } from "react";

import "./globals.css";

export const metadata: Metadata = {
  title: {
    default: "Zrima Docs",
    template: "%s · Zrima Docs",
  },
  description:
    "Zrima recommendation engine documentation: Python core, ONNX scoring model, and native Rust and TypeScript SDKs.",
};

const navigation = [
  {
    title: "Getting started",
    links: [
      { href: "/", label: "Overview" },
      { href: "/docs/quickstart", label: "Quickstart" },
    ],
  },
  {
    title: "Architecture",
    links: [
      { href: "/docs/architecture", label: "How Zrima fits together" },
      { href: "/docs/onnx-model", label: "ONNX model contract" },
      { href: "/docs/python-core", label: "Python reference core" },
    ],
  },
  {
    title: "SDKs",
    links: [
      { href: "/docs/rust-sdk", label: "Rust SDK" },
      { href: "/docs/typescript-sdk", label: "TypeScript SDK" },
    ],
  },
  {
    title: "Reference",
    links: [{ href: "/docs/conformance", label: "Conformance" }],
  },
];

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <body>
        <header className="topbar">
          <Link className="brand" href="/">
            <span className="brand-mark">זְרִימָה</span>
            <span className="brand-name">Zrima</span>
          </Link>
          <span className="topbar-tag">Recommendation engine docs</span>
          <a
            className="topbar-link"
            href="https://github.com/Fatuousnerd/Zrima"
            rel="noreferrer"
            target="_blank"
          >
            GitHub ↗
          </a>
        </header>

        <div className="shell">
          <aside className="sidebar" aria-label="Documentation navigation">
            {navigation.map((section) => (
              <nav key={section.title} className="nav-section">
                <p className="nav-title">{section.title}</p>
                <ul>
                  {section.links.map((link) => (
                    <li key={link.href}>
                      <Link href={link.href}>{link.label}</Link>
                    </li>
                  ))}
                </ul>
              </nav>
            ))}
            <div className="sidebar-note">
              <p>Model artifact</p>
              <code>models/zrima-scoring.onnx</code>
              <a href="/zrima-scoring.onnx" download>
                Download ONNX ↓
              </a>
            </div>
          </aside>

          <main className="content">{children}</main>
        </div>
      </body>
    </html>
  );
}
