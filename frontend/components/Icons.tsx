type P = { className?: string };
const S = (d: string) => function Icon({ className }: P) {
  return (
    <svg className={className} viewBox="0 0 24 24" width="20" height="20" fill="none"
      stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {d.split("|").map((p, i) => <path key={i} d={p} />)}
    </svg>
  );
};

export const Home = S("M3 10.5 12 3l9 7.5|M5.5 9.5V21h13V9.5|M10 21v-6h4v6");
export const Swap = S("M4 8h13|m13 4 4 4-4 4|M20 16H7|m11 4-4-4 4-4");
export const Wallet = S("M4 7.5A2.5 2.5 0 0 1 6.5 5H19v14H6.5A2.5 2.5 0 0 1 4 16.5z|M4 9h15|M16.5 12.5h1.5");
export const Target = S("M12 3v2|M12 19v2|M3 12h2|M19 12h2|M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8");
export const Receipt = S("M6 3h12v18l-3-2-3 2-3-2-3 2z|M9 8h6|M9 12h6");
export const Chart = S("M4 20V9|M10 20V4|M16 20v-7|M22 20H2");
export const Plus = S("M12 5v14|M5 12h14");
export const Sun = S("M12 4V2|M12 22v-2|M4 12H2|M22 12h-2|M6.3 6.3 4.9 4.9|M19.1 19.1l-1.4-1.4|M17.7 6.3l1.4-1.4|M4.9 19.1l1.4-1.4|M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8");
export const Moon = S("M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5");
export const Download = S("M12 4v10|m8 11 4 4 4-4|M4 19h16");
export const Menu = S("M4 7h16|M4 12h16|M4 17h16");
export const Users = S("M8 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7|M2 20c0-3 2.7-5 6-5s6 2 6 5|M16 4.5a3.5 3.5 0 0 1 0 7|M18 20c0-2.2-1-4-2.5-5");
export const Repeat = S("M4 9a5 5 0 0 1 5-5h9|m15 1 3 3-3 3|M20 15a5 5 0 0 1-5 5H6|m9 22-3-3 3-3");
export const Settings = S("M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6|M19.4 13a7.6 7.6 0 0 0 0-2l2-1.4-2-3.4-2.3 1a7.6 7.6 0 0 0-1.7-1l-.3-2.5h-4l-.3 2.5a7.6 7.6 0 0 0-1.7 1l-2.3-1-2 3.4L6.6 11a7.6 7.6 0 0 0 0 2l-2 1.4 2 3.4 2.3-1a7.6 7.6 0 0 0 1.7 1l.3 2.5h4l.3-2.5a7.6 7.6 0 0 0 1.7-1l2.3 1 2-3.4z");
export const Upload = S("M12 20V9|m8 12 4-4 4 4|M4 5h16");
export const Camera = S("M4 8h3l1.5-2h7L17 8h3v11H4z|M12 16a3 3 0 1 0 0-6 3 3 0 0 0 0 6");
export const Chevron = S("m9 6 6 6-6 6");
export const ChevronDown = S("m6 9 6 6 6-6");
export const Bell = S("M6 9a6 6 0 1 1 12 0c0 4 1.2 5.4 2 6H4c.8-.6 2-2 2-6|M10 20a2 2 0 0 0 4 0");
export const Filter = S("M3 5h18|M7 12h10|M11 19h2");
export const Search = S("M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14|m16 16-4-4");
export const Grid = S("M4 4h7v7H4z|M13 4h7v7h-7z|M4 13h7v7H4z|M13 13h7v7h-7z");
export const Check = S("m5 12 5 5L20 6");
export const Close = S("M6 6l12 12|M18 6 6 18");
