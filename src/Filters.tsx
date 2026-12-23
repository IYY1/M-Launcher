// الفلاتر والترتيب فوق الرئيسية: المنصة، المدة، الحالة، الملكية، والترتيب.

import { useMemo } from "react";
import { tr } from "./i18n";
import { BUCKETS, Chip, PLATFORMS, SORTS, type DurationBucket, type Sort, type Status } from "./appHelpers";
import { STORE_COLOR, STORE_ICON } from "./NewHome";
import { PLATFORM_LABEL, type Game, type Platform } from "./types";

interface Props {
  games: Game[];
  platform: Platform | "all";
  setPlatform: (p: Platform | "all") => void;
  bucket: DurationBucket | null;
  setBucket: (b: DurationBucket | null) => void;
  status: Status | null;
  setStatus: (s: Status | null) => void;
  hiddenCount: number;
  owned: "mine" | "family" | null;
  setOwned: (o: "mine" | "family" | null) => void;
  sort: Sort;
  setSort: (s: Sort) => void;
}

export default function Filters({ games, platform, setPlatform, bucket, setBucket, status, setStatus, hiddenCount, owned, setOwned, sort, setSort }: Props) {
  // المتاجر اللي عندك فيها ألعاب، حتى لو اللعبة مدموجة مع نسخة من متجر ثاني (مثل نفس اللعبة في Steam و Epic)
  const shownPlatforms = useMemo(() => {
    const present = new Set<Platform>();
    for (const g of games) {
      present.add(g.platform);
      for (const alt of g.alternatives) present.add(alt.platform);
    }
    // Xbox موجودة دايم (أكثر منصة بعد Steam و Epic)، والباقي يطلع إذا عندك منه لعبة.
    return PLATFORMS.filter((p) => p === "xbox" || present.has(p));
  }, [games]);
  const activeCount = Number(platform !== "all") + Number(bucket !== null) + Number(status !== null) + Number(owned !== null);
  return (
    <section className="filters filters-panel" aria-label={tr("الفلاتر", "Filters")}>
      <div className="filter-row">
        <span className="filter-label">{tr("المنصة", "Platform")}</span>
        <Chip active={platform === "all"} onClick={() => setPlatform("all")}>
          {tr("الكل", "All")}
        </Chip>
        {shownPlatforms.map((p) => (
          <Chip key={p} active={platform === p} onClick={() => setPlatform(p)}>
            {STORE_ICON[p] && (
              <svg className="chip-store-ic" viewBox="0 0 24 24" aria-hidden="true" style={{ color: STORE_COLOR[p] }}>
                <path d={STORE_ICON[p]} />
              </svg>
            )}
            {PLATFORM_LABEL[p]}
          </Chip>
        ))}
        {activeCount > 0 && (
          <button
            type="button"
            className="filter-clear"
            onClick={() => {
              setPlatform("all");
              setBucket(null);
              setStatus(null);
              setOwned(null);
            }}
          >
            {tr(`مسح الفلاتر (${activeCount})`, `Clear filters (${activeCount})`)}
          </button>
        )}
      </div>
      <div className="filter-row">
        <span className="filter-label">{tr("المدة", "Length")}</span>
        {BUCKETS.map((b) => (
          <Chip
            key={b.id}
            active={bucket === b.id}
            onClick={() => setBucket(bucket === b.id ? null : b.id)}
          >
            {b.label}
          </Chip>
        ))}
        <span className="filter-sep" />
        <span className="filter-label">{tr("الحالة", "Status")}</span>
        <Chip
          active={status === "installed"}
          onClick={() => setStatus(status === "installed" ? null : "installed")}
        >
          {tr("مثبّتة", "Installed")}
        </Chip>
        <Chip
          active={status === "notInstalled"}
          onClick={() => setStatus(status === "notInstalled" ? null : "notInstalled")}
        >
          {tr("غير مثبّتة", "Not installed")}
        </Chip>
        {hiddenCount > 0 && (
          <Chip active={status === "hidden"} onClick={() => setStatus(status === "hidden" ? null : "hidden")}>
            {tr(`المخفية (${hiddenCount})`, `Hidden (${hiddenCount})`)}
          </Chip>
        )}
        {games.some((g) => g.ownership) && (
          <>
            <span className="filter-sep" />
            <span className="filter-label">{tr("الملكية", "Ownership")}</span>
            <Chip active={owned === "mine"} onClick={() => setOwned(owned === "mine" ? null : "mine")}>
              {tr("لي", "Mine")}
            </Chip>
            <Chip active={owned === "family"} onClick={() => setOwned(owned === "family" ? null : "family")}>
              {tr("العائلة", "Family")}
            </Chip>
          </>
        )}
        <span className="filter-sep" />
        <span className="filter-label">{tr("الترتيب", "Sort")}</span>
        {SORTS.map((s) => (
          <Chip key={s.id} active={sort === s.id} onClick={() => setSort(s.id)}>
            {s.label}
          </Chip>
        ))}
      </div>
    </section>
  );
}
