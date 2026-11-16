"""Pinned HTML attribute states and KSES normalization; native PHP is the oracle."""
import random

def hair_programs():
    seeds = [b'', b'href=x', b'HREF="https://example.test/?a=1&amp;b=2"', b'disabled empty= checked=""',
             b'HREF=one href=two', b'x=first X=second', b'0 1="x" 01="y" -1', b'=foo ==bar',
             b'x="unfinished', b"x='unfinished", b'x="a>b" y=z', b'x=a/b /', b'/// checked / >ignored',
             b'x= y=1', b'x=\t>tail', b'x="a\r\nb\rc\0"', b'x\0y=1 X\0Y=2',
             b"href='java&#x73;cript:alert(1)'", b'href="https&colon;//example.test"', b'href=&notit;',
             b'data-x="&fjlig;&NotEqualTilde;&amp="', b'x="<&>\'&quot;"', b'x\x0by=z', b'x\xff=\xff',
             b'class="one" CLASS="two"', b'href=javascript:javascript:javascript:foo', b'src="feed:javascript:x"',
             b'action="\\0java\x00script:x"', b'a"b=one c\'d=two', b'a=b=c', b'xmlns=evil:x', b'cite="a&#0;b"']
    rng = random.Random(20261116)
    out=[]
    for i in range(1024):
        text=seeds[i % len(seeds)] if i < 256 else rng.choice(seeds)+rng.choice([b' ',b'/',b'\n',b'>',b'\0',b''])+rng.choice(seeds)
        case={'hex':text.hex(), 'allowed':[['http','https'], [], ['javascript'], ['feed','https'], ['mailto','http']][i%5]}
        if i%7==0: case['uris'] = [[], ['href'], ['data-x', 'src'], [0, 'xmlns']][i//7%4]
        out.append(case)
    return out
