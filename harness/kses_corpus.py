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

def data_programs():
    seeds=[b'', b'plain & raw > tail', b'<b>bold</b><i title="x">i</i>', b'<A HREF="javascript:foo" title="&amp;">link</A>',
           b'<script>alert(1)</script><style>x</style>', b'<img src=x /><br/>', b'<abbr title="a>b">x</abbr>',
           b'<!-- a--b- -->', b'<!--<script>x</script>-->', b'<!-- unfinished', b'<!-- a\n > b -->tail',
           b'</! weird><!a <b>>', b'<!DOCTYPE html>', b'<:::>< 123 /><-x>', b'< b>test< / b>', b'<<b>nested</b>>',
           b'<a href="https://example.test/?x=1&y=2" target=x>go</a>', b'<q cite="java&#x73;cript:x">q</q>',
           b'<del datetime="a\r\nb">x</del>', b'<a href=one href=two title>go</a>', b'<b / >x</b >',
           b'<?php echo "x";?>', b'<!a <script>bad</script>>', b'<a title="\\\"x">x</a>', b'\0\\0a\x01b\x7fc',
           b'&NotEqualTilde; &#0; &#xD800; &amp; &bogus;', b'\xff<a title="\xff">x</a>',
           b'<!--x<!--y-->z-->', b'<a title="unterminated', b'<a href=x/>', b'<!--\n', b'<!--x\n-->',
           b'<a data-foo=x data-*=y data-wp=x>z</a>']
    rng=random.Random(20261120)
    out=[]
    for i in range(1024):
        text=seeds[i%len(seeds)] if i<256 else rng.choice(seeds)+rng.choice([b'',b' ',b'<',b'>'])+rng.choice(seeds)
        case={'hex':text.hex()}
        if i%4==0: case['defaults']=True
        if i%9==0: case['context'] = ['user_description', 'pre_term_description', 'pre_user_description', 'strip', 'sanitize_option_date_format'][i//9%5]
        if i%13==0: case['pre']='injected <a href="javascript:bad">x</a><strong>safe</strong>'
        if i%11==0: case['tags'] = {'a': {'href':True,'data-*':True},'b':True,'strong':{},'custom':{}}
        if i%17==0: case['protocols']=['https', 'javascript']
        out.append(case)
    return out
