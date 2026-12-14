/** Any JSON value, as it crosses the wire. */
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };


/** Free JSON fields a channel keeps on an extension or a session; the core never reads them. */
export type Metadata = Record<string, Json>;
