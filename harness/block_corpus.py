"""Block token grammar, recovery and serialization inputs; PHP supplies outputs."""
import json
import random

COUNT = 2048

def programs():
    seeds = [b'', b'0', b'plain\xff\0text', b'<!-- wp:paragraph -->text<!-- /wp:paragraph -->',
             b'before<!-- wp:separator /-->after', b'<!-- wp:core/group -->0<!-- wp:p /-->0<!-- /wp:group -->',
             b'<!-- wp:a -->one<!-- wp:b -->two<!-- /wp:wrong -->three<!-- /wp:a -->tail',
             b'<!-- wp:a -->one<!-- wp:b -->two', b'<!-- /wp:a -->rest<!-- wp:b /-->',
             b'<!--wp:p /-->', b'<!-- wp:p/-->', b'<!-- wp:P /-->', b'<!-- wp:0p /-->',
             b'<!-- wp:a/b/c /-->', b'<!-- \t\f\r\nwp:ns-x/block_9 \n/-->', b'<!-- \vwp:p /-->',
             b'<!-- wp:p {} /-->', b'<!-- wp:p {"x":"} -->"} /-->tail', b'<!-- wp:p {{}} /-->',
             b'<!-- wp:p {bad} -->x<!-- /wp:p -->', b'<!-- /wp:p {"x":1} /-->',
             b'<!-- wp:p {"a":1,"a":2,"0":"x","01":"y"} /-->',
             b'<!-- wp:p {"x":"\\ud800"} /-->', b'<!-- wp:p {"x":"\xff"} /-->',
             b'<!-- wp:p {"n":1e999} /-->', b'<!-- wp:p {"n":9223372036854775808} /-->',
             b'<!-- wp:p {}-->bad<!-- wp:q /-->', b'<!-- wp:a -->0<!-- /wp:a -->',
             b'<!-- wp:a --><!-- wp:b -->0<!-- /wp:b --><!-- /wp:a -->',
             b'<!-- wp:a --><!-- wp:b /--><!-- /wp:a -->',
             b'<!-- wp:a -->before<!-- wp:b -->after', b'<!-- wp:a --><!-- /wp:b -->',
             b'<!-- wp:p {"x":"\\\\\\\"--<>&/\xe2\x80\xa8\xe2\x80\xa9"} /-->',
             b'<!-- wp:p {"x":{"inner":[{},[],true,false,null,0]}} -->body<!-- /wp:p -->']
    attrs = [None, False, True, 0, 1, 1.0, -0.0, [], {}, {'x':'"\\--<>&/ é 😀\u2028\u2029\0\n'},
             {'0':'zero','1':'one'}, {'1':'one','0':'zero'}, {'01':'leading','-1':'negative'},
             {'n':1e23}, {'n':1e16}, {'n':1e17}, {'n':1e-4}, {'n':1e-5}, {'n':5e-324},
             {'n':2.2250738585072014e-308}, {'n':1.0000000000000002}, {'n':-0.0},
             {'nested':{'x':[True,[],{}, {'a':'b'}]}}, {'x':'---"--\\"'}]
    rng = random.Random(20261116)
    out=[]
    tokens = [b'<!-- wp:p -->', b'<!-- /wp:p -->', b'<!-- wp:ns/group {} -->', b'<!-- wp:ns/group /-->',
              b'<!-- wp:q {"x":1} /-->', b'<!-- wp:x {{}} /-->', b'<!-- wp:x {"a":"} -->"} /-->']
    for i in range(COUNT):
        if i < 512: text = seeds[i % len(seeds)]
        elif i < 1024:
            text = b''.join(rng.choice(tokens + seeds[:3] + [b'0',b' ',b'<p>text</p>']) for _ in range(i % 9 + 1))
        elif i < 1536:
            name = rng.choice([b'p', b'ns-x/q_2', b'P', b'0p', b'a/b/c', b'core/foo', b'x-', b'a_'])
            ws = rng.choice([b' ',b'\t',b'\r\n',b'\v',b'',b'\f'])
            attributes = rng.choice([b'',b'{} ',b'{bad} ',b'{"x":"a} b"} ',b'{{}} ',b'{}}} ',b'{"x":1} ',b'{"x":} '])
            text = b'head<!--' + ws + rng.choice([b'',b'/']) + b'wp:' + name + ws + attributes + rng.choice([b'',b'/']) + b'-->tail'
        elif i < 1792:
            # JSON depth boundaries and malformed/escaped attribute contents.
            depth = [1,4,64,127,128,255,510,511,512,513][i%10]
            text = b'<!-- wp:p {"x":' + b'['*depth + b'0' + b']'*depth + b'} /-->'
        else:
            depth=i%64+1
            text=b'lead'+b'<!-- wp:a -->'*depth+b'0'+b'<!-- /wp:b -->'*(depth-(i%3))+b'tail'
        if i == COUNT-1: text = b'<!-- wp:x {' * 4096
        value = attrs[i%len(attrs)]
        if i%19==0: value={'n':rng.uniform(-1,1)*10**rng.randrange(-200,200)}
        out.append({'hex':text.hex(), 'attrs':value,
                    'name':[None,False,'core/paragraph','ns/custom','core/','x/core/y',123][i%7]})
    return out

FILTER_COUNT = 512

def filter_programs():
    values = [None, False, True, 0, 1, '', '<b>bold</b><script>bad</script>',
              {'html':'<a href="javascript:bad">go</a>', 'nested':['<i>x</i>',None,7]},
              {'<b>x</b>':'first', 'x':'last', '<i>x</i>':'collision'},
              {'0':'a', '01':'b', '<b>0</b>':'c'}, {'tagName':'div'}, {'tagName':'b'},
              {'nested':{'tagName':'script'},'tagName':'strong'}, {'tagName':False}, {'tagName':1},
              {'tagName':'<b>b</b>'}, {'name':'a&b &bogus; &#x41;'}, {'x':'<!-- a--b- -->'},
              {'attrs':['--<>&"\\', {'<script>bad</script>':'<q cite="javascript:x">x</q>'}]},
              {'nested':[{'tagName':'b'}, {'tagName':'x-bad'}], '0':'<script>x</script>'}]
    bodies = [b'<script>saved HTML stays</script>', b'0', b'', b'<b>body</b>', b'raw\xff\0html']
    rng = random.Random(20261121)
    out=[]
    for i in range(FILTER_COUNT):
        value = values[i%len(values)]
        # Template-part tagName arrays are an explicit PHP error path, tested
        # separately; ordinary blocks accept arbitrary nested attribute arrays.
        name = ['paragraph','template-part','ns/custom'][i%3]
        attrs = {'value':value} if i%4==0 else value
        if not isinstance(attrs,dict): attrs={'value':attrs}
        encoded=json.dumps(attrs,ensure_ascii=False,separators=(',',':')).encode()
        opening = b'<!-- wp:' + name.encode() + b' ' + encoded + b' -->'
        text=opening + bodies[i%len(bodies)] + b'<!-- /wp:' + name.encode() + b' -->'
        if i%7==0:
            text = b'<!-- wp:group --><p>outer</p>'+text+b'<!-- wp:separator /--><!-- /wp:group -->'
        if i%11==0:
            text = b'prefix<!-- invalid---->\n<!-- wp:paragraph ---><b>inside</b><!-- /wp:paragraph --->'+text
        if i%17==0:
            text = b'<!-- no\nmatch--->'+text+b'<!-- many------>'
        if i%23==0:
            text = b'<!-- wp:p {bad} /-->' + text
        out.append({'hex':text.hex(), 'value':value, 'block_name':'core/'+name if '/' not in name else name,
                    'context':['data','strip',{'a':{'href':True},'b':{},'strong':{},'q':{'cite':True}},'user_description'][i%4],
                    'allowed':[['http','https'],[],['javascript']][i%3]})
    return out
