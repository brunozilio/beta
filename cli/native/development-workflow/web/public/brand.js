export const LOGO = "/own/logo.png";
export const brand = { name: "", title: "" };

export function named(name) {
  if (!name || name === brand.name) return;
  brand.name = name;
  brand.title = name.charAt(0).toUpperCase() + name.slice(1);
  document.title = brand.title;
}
