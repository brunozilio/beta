import { NEXT } from "./connect.js";

const next = sessionStorage.getItem(NEXT);
location.replace(next?.startsWith("/own/connect?") ? next : "/");
