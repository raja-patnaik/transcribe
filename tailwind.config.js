/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  darkMode: 'class',
  theme: {
    extend: {
      fontFamily: {
        mono: ['ui-monospace', 'SFMono-Regular', 'Menlo', 'Consolas', 'monospace'],
      },
      colors: {
        speaker: {
          1: '#60a5fa',
          2: '#f472b6',
          3: '#facc15',
          4: '#34d399',
          5: '#fb923c',
          6: '#a78bfa',
          7: '#22d3ee',
          8: '#f87171',
        },
      },
    },
  },
  plugins: [],
};
