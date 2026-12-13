/** `sdk::Model`, `sdk::Capabilities`: what a provider lists. */
export interface Model {
  /** `<provider>:<id>`. */
  id: string;
  label: string;
  provider: string;
  window: number | null;
  capabilities: Capabilities | null;
}

export interface Capabilities {
  reasoning: boolean;
  adaptive_thinking: boolean;
  max_output_tokens: number | null;
  auto_compact_token_limit: number | null;
  reasoning_levels: string[];
  endpoints: string[];
  complete: boolean;
}

export type Effort = "minimal" | "low" | "medium" | "high" | "xhigh" | "max";

/** A model of a provider instance, with its effort: what an agent runs on. */
export interface LanguageModel {
  readonly id: string;
  readonly provider: import("./provider").Provider;
  readonly effort: Effort;
  metadata: import("./extensions").Metadata;
  /** Its window and capabilities, asked of the provider. */
  describe(): Promise<Model>;
  with(options: { effort?: Effort }): LanguageModel;
}
