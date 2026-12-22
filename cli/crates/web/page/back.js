import { NEXT } from "./connect.js";
import { keptPlace } from "./place.js";

const place = keptPlace();
const next = sessionStorage.getItem(NEXT);
location.replace(["/own/connect?", "/own/authorize?"].some((each) => next?.startsWith(each)) ? next : place);
