import type { Metadata, Viewport } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "Menage — Keuangan Keluarga",
  description: "Pencatatan keuangan keluarga dengan ledger double-entry.",
  manifest: "/api/manifest.webmanifest",
  applicationName: "Menage",
  appleWebApp: { capable: true, statusBarStyle: "default", title: "Menage" },
  icons: {
    icon: [
      { url: "/api/icons/favicon.ico", sizes: "any" },
      { url: "/api/icons/icon-192.png", sizes: "192x192", type: "image/png" },
      { url: "/api/icons/icon-512.png", sizes: "512x512", type: "image/png" },
    ],
    apple: "/api/icons/apple-touch-icon.png",
  },
};

export const viewport: Viewport = {
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#0f766e" },
    { media: "(prefers-color-scheme: dark)", color: "#0a1120" },
  ],
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  interactiveWidget: "resizes-content",
};

// tema dipasang sebelum paint supaya tidak berkedip
const boot = `(function(){try{var t=localStorage.getItem('theme')||(matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light');document.documentElement.dataset.theme=t;var a=localStorage.getItem('accent');if(/^#[0-9a-fA-F]{6}$/.test(a||'')){var e=document.documentElement;e.dataset.accent='1';e.style.setProperty('--accent',a);var c=[1,3,5].map(function(i){return parseInt(a.slice(i,i+2),16)/255}).map(function(x){return x<=0.03928?x/12.92:Math.pow((x+0.055)/1.055,2.4)});var L=0.2126*c[0]+0.7152*c[1]+0.0722*c[2];e.style.setProperty('--accent-ink',L>0.62?'#101828':'#ffffff');}}catch(e){}})();`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="id" suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: boot }} />
      </head>
      <body>
        {children}
        <script
          dangerouslySetInnerHTML={{
            __html: `if('serviceWorker' in navigator){window.addEventListener('load',function(){navigator.serviceWorker.register('/sw.js').then(function(reg){
              reg.addEventListener('updatefound',function(){var w=reg.installing;if(!w)return;w.addEventListener('statechange',function(){
                if(w.state==='installed'&&navigator.serviceWorker.controller){window.dispatchEvent(new CustomEvent('sw-update',{detail:reg}));}
              });});
              setTimeout(function(){if(reg.waiting&&navigator.serviceWorker.controller)window.dispatchEvent(new CustomEvent('sw-update',{detail:reg}));},1500);
            }).catch(function(){})})}`,
          }}
        />
      </body>
    </html>
  );
}
