alter table recurring_transactions add column if not exists anchor_day int;

update recurring_transactions
set anchor_day = extract(day from next_run_date)::int
where anchor_day is null;
