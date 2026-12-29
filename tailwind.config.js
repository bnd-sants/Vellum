/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "var(--v-bg)",
        surface: "var(--v-surface)",
        "surface-alt": "var(--v-surface-alt)",
        border: "var(--v-border)",
        text: "var(--v-fg)",
        muted: "var(--v-muted)",
        accent: "var(--v-accent)",
        "accent-2": "var(--v-accent-2)",
        danger: "var(--v-danger)",
        success: "var(--v-success)",
        warning: "var(--v-warning)",
      },
      fontFamily: {
        sans: ['"Segoe UI Variable"', '"Segoe UI"', "system-ui", "sans-serif"],
        mono: ['"Cascadia Code"', '"JetBrains Mono"', "Consolas", "monospace"],
      },
    },
  },
  plugins: [],
};
