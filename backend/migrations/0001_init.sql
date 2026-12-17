-- Family finance management schema (module 20 of DOC WEB.md)
create extension if not exists pgcrypto;

create table users (
    id uuid primary key default gen_random_uuid(),
    email text not null unique,
    password_hash text not null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);

create table families (
    id uuid primary key default gen_random_uuid(),
    name text not null,
    currency text not null default 'IDR',
    timezone text not null default 'Asia/Jakarta',
    settings jsonb not null default '{}'::jsonb,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);

create table sessions (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users(id) on delete cascade,
    family_id uuid not null references families(id) on delete cascade,
    token_hash text not null unique,
    csrf_hash text not null,
    expires_at timestamptz not null,
    revoked_at timestamptz,
    created_at timestamptz not null default now()
);
create index sessions_user_idx on sessions(user_id);

create table family_members (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    name text not null,
    relationship text,
    birth_date date,
    avatar_path text,
    notes text,
    is_active boolean not null default true,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);
create index members_family_idx on family_members(family_id, is_active);

create table wallets (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    name text not null,
    type text not null check (type in ('personal','shared')),
    owner_member_id uuid references family_members(id) on delete restrict,
    currency text not null default 'IDR',
    description text,
    is_active boolean not null default true,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    check (type = 'shared' or owner_member_id is not null)
);
create index wallets_family_idx on wallets(family_id, is_active);
create index wallets_owner_idx on wallets(owner_member_id);

create table transaction_categories (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    name text not null,
    kind text not null check (kind in ('income','expense')),
    is_active boolean not null default true,
    created_at timestamptz not null default now(),
    unique (family_id, kind, name)
);

create table transactions (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    wallet_id uuid not null references wallets(id) on delete restrict,
    transfer_wallet_id uuid references wallets(id) on delete restrict,
    category_id uuid references transaction_categories(id) on delete restrict,
    member_id uuid references family_members(id) on delete restrict,
    created_by uuid not null references users(id),
    transaction_type text not null check (transaction_type in ('income','expense','transfer','adjustment','reversal')),
    amount numeric(20,2) not null check (amount <> 0),
    transaction_date date not null,
    description text,
    reference_number text,
    status text not null default 'draft' check (status in ('draft','posted','reversed')),
    idempotency_key text,
    reversal_of uuid references transactions(id) on delete restrict,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    unique (family_id, idempotency_key),
    check ((transaction_type = 'transfer') = (transfer_wallet_id is not null)),
    check ((transaction_type = 'reversal') = (reversal_of is not null))
);
create index tx_family_date_idx on transactions(family_id, transaction_date desc);
create index tx_wallet_idx on transactions(wallet_id, transaction_date desc);
create index tx_member_idx on transactions(member_id);
create index tx_status_idx on transactions(family_id, status);
create unique index tx_reversal_once on transactions(reversal_of) where reversal_of is not null;

create table ledger_accounts (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    code text not null,
    name text not null,
    account_type text not null check (account_type in ('asset','income','expense','equity')),
    wallet_id uuid references wallets(id) on delete cascade,
    created_at timestamptz not null default now(),
    unique (family_id, code)
);

create table ledger_entries (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    transaction_id uuid not null references transactions(id) on delete restrict,
    account_id uuid not null references ledger_accounts(id) on delete restrict,
    debit numeric(20,2) not null default 0 check (debit >= 0),
    credit numeric(20,2) not null default 0 check (credit >= 0),
    entry_date date not null,
    created_at timestamptz not null default now(),
    check (debit = 0 or credit = 0),
    check (debit > 0 or credit > 0)
);
create index ledger_tx_idx on ledger_entries(transaction_id);
create index ledger_account_idx on ledger_entries(account_id);

-- posted ledger entries are immutable
create function ledger_entries_immutable() returns trigger language plpgsql as $$
begin
    -- restore path sets menage.restore = 'on' inside its transaction only
    if coalesce(current_setting('menage.restore', true), 'off') = 'on' then
        if tg_op = 'DELETE' then return old; end if;
        return new;
    end if;
    raise exception 'ledger entries are immutable';
end $$;

create trigger ledger_entries_no_update before update or delete on ledger_entries
for each row execute function ledger_entries_immutable();

create table savings_goals (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    name text not null,
    description text,
    target_amount numeric(20,2) not null check (target_amount > 0),
    target_date date,
    owner_member_id uuid references family_members(id) on delete restrict,
    goal_type text not null default 'purchase',
    status text not null default 'active' check (status in ('active','achieved','cancelled')),
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);
create index goals_family_idx on savings_goals(family_id, status);

create table goal_allocations (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    goal_id uuid not null references savings_goals(id) on delete cascade,
    wallet_id uuid not null references wallets(id) on delete restrict,
    amount numeric(20,2) not null check (amount > 0),
    status text not null default 'active' check (status in ('active','released','used')),
    released_at timestamptz,
    created_at timestamptz not null default now()
);
create index alloc_goal_idx on goal_allocations(goal_id, status);
create index alloc_wallet_idx on goal_allocations(wallet_id, status);

create table recurring_transactions (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    wallet_id uuid not null references wallets(id) on delete restrict,
    transfer_wallet_id uuid references wallets(id) on delete restrict,
    category_id uuid references transaction_categories(id) on delete restrict,
    member_id uuid references family_members(id) on delete restrict,
    transaction_type text not null check (transaction_type in ('income','expense','transfer')),
    amount numeric(20,2) not null check (amount > 0),
    description text,
    frequency text not null check (frequency in ('daily','weekly','monthly','yearly','custom')),
    interval_count int not null default 1 check (interval_count > 0),
    next_run_date date not null,
    is_active boolean not null default true,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);

create table recurring_executions (
    id uuid primary key default gen_random_uuid(),
    recurring_id uuid not null references recurring_transactions(id) on delete cascade,
    run_date date not null,
    transaction_id uuid references transactions(id) on delete set null,
    created_at timestamptz not null default now(),
    unique (recurring_id, run_date)
);

create table bills (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    name text not null,
    amount numeric(20,2) not null check (amount > 0),
    due_date date not null,
    status text not null default 'unpaid' check (status in ('unpaid','paid','cancelled')),
    wallet_id uuid references wallets(id) on delete restrict,
    category_id uuid references transaction_categories(id) on delete restrict,
    notes text,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);
create index bills_family_due_idx on bills(family_id, due_date);

create table bill_payments (
    id uuid primary key default gen_random_uuid(),
    bill_id uuid not null references bills(id) on delete cascade,
    amount numeric(20,2) not null check (amount > 0),
    paid_at timestamptz not null default now(),
    transaction_id uuid references transactions(id) on delete set null
);

create table attachments (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    transaction_id uuid not null references transactions(id) on delete cascade,
    path text not null,
    original_name text not null,
    mime text not null,
    size_bytes bigint not null,
    created_at timestamptz not null default now()
);
create index attach_tx_idx on attachments(transaction_id);

create table activity_logs (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    user_id uuid references users(id) on delete set null,
    action text not null,
    entity_type text,
    entity_id uuid,
    metadata jsonb not null default '{}'::jsonb,
    created_at timestamptz not null default now()
);
create index activity_family_idx on activity_logs(family_id, created_at desc);

create table settings (
    family_id uuid primary key references families(id) on delete cascade,
    data jsonb not null default '{}'::jsonb,
    updated_at timestamptz not null default now()
);

create table export_jobs (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    kind text not null,
    format text not null check (format in ('xlsx','pdf','csv')),
    status text not null default 'pending' check (status in ('pending','processing','completed','failed','expired')),
    filters jsonb not null default '{}'::jsonb,
    file_path text,
    error text,
    created_at timestamptz not null default now(),
    completed_at timestamptz,
    expires_at timestamptz
);
create index export_family_idx on export_jobs(family_id, created_at desc);

create table backup_records (
    id uuid primary key default gen_random_uuid(),
    family_id uuid not null references families(id) on delete cascade,
    status text not null default 'pending' check (status in ('pending','processing','completed','failed','expired')),
    file_path text,
    checksum text,
    manifest jsonb not null default '{}'::jsonb,
    format_version int not null default 1,
    error text,
    created_at timestamptz not null default now(),
    completed_at timestamptz,
    expires_at timestamptz
);
create index backup_family_idx on backup_records(family_id, created_at desc);