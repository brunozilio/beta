import type { Metadata } from "./json";
import type { Provider } from "./provider";

export interface Capabilities {
  reasoning: boolean;
  adaptive_thinking: boolean;
  max_output_tokens: number | null;
  auto_compact_token_limit: number | null;
  reasoning_levels: string[];
  endpoints: string[];
  complete: boolean;
}


export interface Model {
  id: string;
  label: string;
  provider: string;
  window: number | null;
  capabilities: Capabilities | null;
}


export type Effort = "minimal" | "low" | "medium" | "high" | "xhigh" | "max";


export interface LanguageModel {
  readonly id: string;
  readonly provider: Provider;
  readonly effort: Effort;
  metadata: Metadata;
  describe(): Promise<Model>;
  with(options: { effort?: Effort }): LanguageModel;
}

