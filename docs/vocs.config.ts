import { defineConfig } from "vocs/config"

export default defineConfig({
  title: "RattleFuzz",
  description: "Test Rattle programs with reproducible inputs and small counterexamples.",
  rootDir: ".",
  renderStrategy: "full-static",
  basePath: process.env.PAGES_BASE_PATH || "/",
  accentColor: "light-dark(#ad5407, #ffbd52)",
  topNav: [
    { text: "Docs", link: "/introduction/getting-started" },
    { text: "CLI reference", link: "/reference/rf" },
  ],
  sidebar: [
    { text: "Introduction", items: [
      { text: "Getting Started", link: "/introduction/getting-started" },
      { text: "Installation", link: "/introduction/installation" },
      { text: "Prompting", link: "/introduction/prompting" },
      { text: "Documentation for agents", link: "/introduction/agents" },
    ] },
    { text: "Testing", items: [
      { text: "Writing tests", link: "/testing" },
      { text: "Fuzz testing", link: "/testing/fuzz-testing" },
      { text: "Invariant testing", link: "/testing/invariant-testing" },
      { text: "Replaying failures", link: "/testing/replay" },
    ] },
    { text: "Reference", items: [
      { text: "rf", link: "/reference/rf" },
      { text: "rf.json", link: "/reference/configuration" },
      { text: "Harness protocol", link: "/reference/protocol" },
    ] },
  ],
})
