import { describe, expect, test } from "bun:test";
import { emptyReason } from "./emptyState";

const source = (over = {}) => ({
  publicId: "s",
  name: "S",
  url: "https://jobs.lever.co/s",
  adapter: "lever",
  status: "active",
  enabled: true,
  lastAttemptAt: 5,
  lastSuccessAt: 5,
  consecutiveFailures: 0,
  ...over,
});
const base = {
  search: "",
  filtersActive: false,
  minScore: 0,
  sources: [],
  hasAnyJob: false,
};

describe("jobs empty state", () => {
  test("explains the missing source first when nothing filters", () => {
    expect(emptyReason(base)).toBe("no-sources");
    expect(emptyReason({ ...base, sources: undefined })).toBe("no-sources");
  });

  test("filters explain the empty list only when some job exists", () => {
    const some = { ...base, hasAnyJob: true };
    expect(emptyReason({ ...some, search: " rust " })).toBe("search");
    expect(emptyReason({ ...some, filtersActive: true })).toBe("filters");
    expect(emptyReason({ ...some, minScore: 70 })).toBe("min-score");
  });

  test("the default 70% filter never hides a missing source", () => {
    expect(emptyReason({ ...base, minScore: 70 })).toBe("no-sources");
    expect(emptyReason({ ...base, search: "rust", minScore: 70 })).toBe(
      "no-sources",
    );
  });

  test("distinguishes inactive, never collected and empty collections", () => {
    expect(
      emptyReason({ ...base, sources: [source({ status: "draft" })] }),
    ).toBe("sources-inactive");
    expect(
      emptyReason({ ...base, sources: [source({ lastAttemptAt: null })] }),
    ).toBe("never-collected");
    expect(emptyReason({ ...base, sources: [source()] })).toBe(
      "collected-nothing",
    );
  });
});
