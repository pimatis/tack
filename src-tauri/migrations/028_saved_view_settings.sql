-- full saved views: store the view type, board grouping and sort order next
-- to the filter snapshot. columns stay nullable so views saved before this
-- migration keep applying only their filters and leave the current view
-- settings untouched
ALTER TABLE saved_views ADD COLUMN view_type TEXT;
ALTER TABLE saved_views ADD COLUMN group_by TEXT;
ALTER TABLE saved_views ADD COLUMN sort TEXT;
