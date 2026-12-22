"""Draws the logo, a hammer forging a red-hot hat on an anvil: logo.svg and logo.png."""
import math, random, subprocess
random.seed(11)
W,H=640,550
CROWN="M128 272 C126 200 136 122 174 102 C200 88 222 114 248 116 C276 118 300 84 336 98 C374 114 388 198 390 272 C310 294 208 294 128 272 Z"
BAND="M127 224 C206 248 310 248 389 224 L391 274 C310 298 208 298 127 274 Z"
BRIM="M4 278 C30 248 80 250 128 262 C206 288 312 288 390 262 C438 250 488 248 514 278 C480 332 368 356 259 356 C150 356 38 332 4 278 Z"
ANVIL="M168 366 L520 366 L520 404 C474 406 430 416 408 438 C392 456 398 480 424 492 L462 504 Q474 510 474 538 L166 538 Q166 510 178 504 L216 492 C242 480 248 456 232 438 C206 414 120 416 58 378 L168 378 Z"
DEFS='''<linearGradient id="brim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff4a2e"/><stop offset="1" stop-color="#b3121f"/></linearGradient>
<radialGradient id="crown" gradientUnits="userSpaceOnUse" cx="340" cy="100" r="235"><stop offset="0" stop-color="#ffe9a0"/><stop offset=".22" stop-color="#ffac38"/><stop offset=".55" stop-color="#fb4a2a"/><stop offset="1" stop-color="#d11c26"/></radialGradient>
<linearGradient id="steel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#aab4c4"/><stop offset="1" stop-color="#5c6677"/></linearGradient>
<linearGradient id="head" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#d9e0ea"/><stop offset="1" stop-color="#8c97a8"/></linearGradient>'''
IX,IY=366,206   # where the hammer lands
rays=[]
# Two fans, left and right of the hammer: none where the head or handle is.
for lo,hi,n in ((186,238,7),(-16,34,5)):
    for k in range(n):
        a=math.radians(lo+(hi-lo)*k/(n-1)+random.uniform(-3,3))
        r0=random.uniform(84,100); r1=r0+(random.uniform(66,92) if k%2 else random.uniform(28,46))
        c,s=math.cos(a),math.sin(a); w=5.5
        p=lambda r,o:f"{IX+r*c-o*s:.1f} {IY+r*s+o*c:.1f}"
        rays.append(f'<path d="M{p(r0,0)} L{p(r0+(r1-r0)*.3,w)} L{p(r1,0)} L{p(r0+(r1-r0)*.3,-w)} Z" fill="{"#ffd34d" if k%2 else "#ff9a2e"}"/>')
        r=r1+random.uniform(16,30); z=random.uniform(4,7)
        rays.append(f'<path d="M{p(r-z,0)} L{p(r,z)} L{p(r+z,0)} L{p(r,-z)} Z" fill="#ffb53a"/>')
body=f'''<path d="{ANVIL}" fill="url(#steel)"/><path d="M168 366 L520 366 L520 376 L168 376 Z" fill="#dfe5ee"/>
{"".join(rays)}
<g transform="translate(139 138) scale(.66)"><path d="{BRIM}" fill="url(#brim)"/><path d="{CROWN}" fill="url(#crown)"/>
<path d="M248 116 C238 144 240 172 250 200 C264 172 264 142 248 116 Z" fill="#a80f1e" opacity=".8"/>
<path d="M184 118 C166 142 158 172 156 206" fill="none" stroke="#ffb09a" stroke-width="8" stroke-linecap="round" opacity=".75"/>
<path d="{BAND}" fill="#7d0f1c"/></g>
<g transform="translate({IX} {IY}) rotate(-13)">
<path d="M30 -84 L228 -80 Q246 -79 246 -66 Q246 -53 228 -52 L30 -50 Z" fill="#b9783f"/><path d="M30 -84 L228 -80 Q238 -79 242 -74 L30 -75 Z" fill="#dca066"/>
<path d="M-40 -128 Q-40 -136 -32 -136 L32 -136 Q40 -136 40 -128 L40 -34 L50 -22 L50 -4 Q50 2 44 2 L-44 2 Q-50 2 -50 -4 L-50 -22 L-40 -34 Z" fill="url(#head)"/>
<path d="M-50 -14 L50 -14 L50 -4 Q50 2 44 2 L-44 2 Q-50 2 -50 -4 Z" fill="#ffc25a"/></g>'''
open("logo.svg","w").write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}"><defs>{DEFS}</defs>{body}</svg>')
subprocess.run(["inkscape","logo.svg","-w",str(W),"-o","logo.png"],check=True,stderr=subprocess.DEVNULL)
