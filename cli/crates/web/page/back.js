import { NEXT, keptPlace } from "./place.js";

const place = keptPlace();
const next = sessionStorage.getItem(NEXT);
location.replace(next?.startsWith("/own/authorize?") ? next : place);
