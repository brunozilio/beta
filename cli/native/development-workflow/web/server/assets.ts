import appJs from "../public/app.js" with { type: "file" };
import askingJs from "../public/asking.js" with { type: "file" };
import boardJs from "../public/board.js" with { type: "file" };
import brandJs from "../public/brand.js" with { type: "file" };
import commentsJs from "../public/comments.js" with { type: "file" };
import composerJs from "../public/composer.js" with { type: "file" };
import consolepanelJs from "../public/consolepanel.js" with { type: "file" };
import dialogsJs from "../public/dialogs.js" with { type: "file" };
import diffJs from "../public/diff.js" with { type: "file" };
import diffblockJs from "../public/diffblock.js" with { type: "file" };
import domJs from "../public/dom.js" with { type: "file" };
import editorJs from "../public/editor.js" with { type: "file" };
import indexHtml from "../public/index.html" with { type: "file" };
import logoPng from "../../../../crates/web/page/logo.png" with { type: "file" };
import mdJs from "../public/md.js" with { type: "file" };
import projectsJs from "../public/projects.js" with { type: "file" };
import sashJs from "../public/sash.js" with { type: "file" };
import sessionJs from "../public/session.js" with { type: "file" };
import stylesCss from "../public/styles.css" with { type: "file" };
import timelineJs from "../public/timeline.js" with { type: "file" };

export const ASSETS: Record<string, string> = {
  "/app.js": appJs,
  "/asking.js": askingJs,
  "/board.js": boardJs,
  "/brand.js": brandJs,
  "/comments.js": commentsJs,
  "/composer.js": composerJs,
  "/consolepanel.js": consolepanelJs,
  "/dialogs.js": dialogsJs,
  "/diff.js": diffJs,
  "/diffblock.js": diffblockJs,
  "/dom.js": domJs,
  "/editor.js": editorJs,
  "/index.html": indexHtml,
  "/own/logo.png": logoPng,
  "/md.js": mdJs,
  "/projects.js": projectsJs,
  "/sash.js": sashJs,
  "/session.js": sessionJs,
  "/styles.css": stylesCss,
  "/timeline.js": timelineJs,
};
