// Style sheets are imported for their side effect (the host's bundler handles them).
declare module "*.css";
// Weather icons come in as the text of the SVG file (DESIGN.md 2.3).
declare module "*.svg?raw" {
  const text: string;
  export default text;
}
// Photo wallpapers for Glass v3 (DESIGN.md 1.4b).
declare module "*.webp" {
  const src: string;
  export default src;
}
