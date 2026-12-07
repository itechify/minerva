-- Cozy Markets' usual prices (ADR 0034): a `market_pulls` row for each game world
-- ('cozy:windia', 'cozy:zenith'), its file kept whole in `items`, as maplestory.market's tables
-- were. Additive only: the Worker before this keeps working until the deploy after.
-- maplestory.market's rows ('prices', 'listed') are left for a later migration to delete.

-- When Cozy Markets says the world's next file is due (ms since the Unix epoch): the Worker
-- asks again only once it is. NULL for maplestory.market's rows.
ALTER TABLE market_pulls ADD COLUMN next_at INTEGER;
