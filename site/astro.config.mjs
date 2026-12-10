// @ts-check
import { readFileSync } from 'node:fs';
import casoonPages from '@casoon/pages-theme';
import { defineConfig } from 'astro/config';

// The version comes from the workspace manifest, the single source for all crates.
const version = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8').match(
  /^version = "(.+)"/m
)?.[1];

// Project page: https://casoon.github.io/app-quality-kit/ — `base` is the GitHub Pages path.
export default defineConfig({
  site: 'https://casoon.github.io/app-quality-kit',
  base: '/app-quality-kit/',
  integrations: [
    casoonPages({
      name: 'App Quality Kit',
      description:
        'Review procedures, agent skills and a Rust CLI for testing, usability, visual QA, accessibility, documentation and tutorial videos of Tauri, web and desktop apps.',
      tagline: 'Quality reviews for Tauri and web apps',
      repo: 'casoon/app-quality-kit',
      version,
      license: 'MIT OR Apache-2.0',
      casoon: { path: '/tool-engineering/', label: 'Tool Engineering' },
      lang: 'en',
      showcase: false,
      docsGroups: {
        'getting-started': 'Getting started',
        guides: 'Guides',
        reference: 'Reference',
      },
    }),
  ],
});
