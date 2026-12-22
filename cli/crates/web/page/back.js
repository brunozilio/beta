import { NEXT } from "./connect.js";
import { keptPlace } from "./place.js";

const place = keptPlace();
const next = sessionStorage.getItem(NEXT);
location.replace(next?.startsWith("/own/connect?") ? next : place);
