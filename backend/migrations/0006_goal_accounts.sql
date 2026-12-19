-- Alokasi target menjadi perpindahan dana sungguhan: saldo dompet turun,
-- akun aset target naik, total aset tetap. Log = transaksi allocation.

alter table ledger_accounts
    add column if not exists goal_id uuid unique references savings_goals(id) on delete restrict;

alter table goal_allocations
    add column if not exists transaction_id uuid references transactions(id);

alter table transactions drop constraint transactions_transaction_type_check;
alter table transactions add constraint transactions_transaction_type_check
    check (transaction_type in ('income','expense','transfer','adjustment','reversal','allocation','allocation_release'));

-- Backfill alokasi aktif yang sudah ada: buat akun target + transaksi + jurnal.
do $$
declare
    r record;
    v_user uuid;
    v_goal_acct uuid;
    v_wallet_acct uuid;
    v_tx uuid;
    v_day date;
begin
    for r in
        select ga.id, ga.family_id, ga.goal_id, ga.wallet_id, ga.amount, ga.created_at,
               g.name as goal_name, w.name as wallet_name
        from goal_allocations ga
        join savings_goals g on g.id = ga.goal_id
        join wallets w on w.id = ga.wallet_id
        where ga.status = 'active' and ga.transaction_id is null
    loop
        select created_by into v_user from transactions
         where family_id = r.family_id order by created_at limit 1;
        if v_user is null then
            select id into v_user from users order by created_at limit 1;
        end if;
        if v_user is null then
            continue;
        end if;
        v_day := r.created_at::date;

        select id into v_wallet_acct from ledger_accounts
         where family_id = r.family_id and code = 'ASSET-' || r.wallet_id;
        if v_wallet_acct is null then
            insert into ledger_accounts (family_id, code, name, account_type, wallet_id)
            values (r.family_id, 'ASSET-' || r.wallet_id, r.wallet_name, 'asset', r.wallet_id)
            on conflict (family_id, code) do update set name = excluded.name
            returning id into v_wallet_acct;
        end if;

        insert into ledger_accounts (family_id, code, name, account_type, goal_id)
        values (r.family_id, 'GOAL-' || r.goal_id, 'Target: ' || r.goal_name, 'asset', r.goal_id)
        on conflict (family_id, code) do update set name = excluded.name
        returning id into v_goal_acct;

        insert into transactions (family_id, wallet_id, created_by, transaction_type, amount,
                                  transaction_date, description, status)
        values (r.family_id, r.wallet_id, v_user, 'allocation', r.amount,
                v_day, 'Alokasi ke ' || r.goal_name, 'posted')
        returning id into v_tx;

        insert into ledger_entries (family_id, transaction_id, account_id, debit, credit, entry_date)
        values (r.family_id, v_tx, v_goal_acct, r.amount, 0, v_day),
               (r.family_id, v_tx, v_wallet_acct, 0, r.amount, v_day);

        update goal_allocations set transaction_id = v_tx where id = r.id;
    end loop;
end $$;
