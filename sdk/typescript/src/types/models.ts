import type { Metadata } from "./json";
import type { Provider } from "./provider";

/** What a model declares it can do. */
export interface Capabilities {
  /** Whether it reasons before answering. */
  reasoning: boolean;
  /** Whether it decides on its own how long to reason. */
  adaptive_thinking: boolean;
  /** The output tokens a turn asks for; null leaves it to the provider's `max_output_tokens` setting. */
  max_output_tokens: number | null;
  /** The context at which the provider compacts on its own, if it does. */
  auto_compact_token_limit: number | null;
  /** The efforts it takes. */
  reasoning_levels: string[];
}

/** A model a provider lists. */
export interface Model {
  /** `<provider>:<id>`. */
  id: string;
  /** The name a person reads. */
  label: string;
  /** The provider's id. */
  provider: string;
  /** Its context window in tokens. */
  window: number | null;
  /** What it declares it can do, when the listing says. */
  capabilities: Capabilities | null;
  /** One short line on what it is for, such as its tier or speed, when the provider can say; a person reads it under the name. */
  description?: string | null;
}

/** How hard a model works on a turn. */
export type Effort = "minimal" | "low" | "medium" | "high" | "xhigh" | "max";

/** A model of a provider instance with its effort, what an agent runs on. */
export interface LanguageModel {
  /** The model's id at its provider. */
  readonly id: string;
  /** The provider instance it runs through. */
  readonly provider: Provider;
  /** How hard it works. */
  readonly effort: Effort;
  /** Free fields the channel keeps on it. */
  metadata: Metadata;
  /** The model as its provider lists it. */
  describe(): Promise<Model>;
  /** The same model with another effort. */
  with(options: { effort?: Effort }): LanguageModel;
}
