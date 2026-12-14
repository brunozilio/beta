export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };


export type Metadata = Record<string, Json>;

