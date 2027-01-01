// Native JSON parsing establishes syntax. A bounded lexical walk additionally
// rejects duplicate object keys (including equivalent escaped spellings) and
// excessive nesting, which JSON.parse would otherwise silently accept.
// Callers enforce their existing byte limits before parsing imported data.
export function parseStrictJson(text){
 const result=JSON.parse(text);let i=0;
 const skip=()=>{while(i<text.length&&(text[i]===' '||text[i]==='\t'||text[i]==='\r'||text[i]==='\n'))i++;};
 function string(){
  const start=i++;
  while(i<text.length){
   const c=text[i++];
   if(c==='\\')i++;
   else if(c==='"')return text.slice(start,i);
  }
  throw Error('Invalid JSON string');
 }
 function value(depth){
  if(depth>64)throw Error('JSON nesting exceeds limit');
  skip();
  if(text[i]==='{'){
   i++;skip();const keys=new Set();
   if(text[i]==='}'){i++;return;}
   while(i<text.length){
    skip();const key=JSON.parse(string());
    if(keys.has(key))throw Error('Duplicate JSON key: '+key.slice(0,64));
    keys.add(key);skip();i++;value(depth+1);skip();
    if(text[i++]==='}')return;
   }
  }else if(text[i]==='['){
   i++;skip();if(text[i]===']'){i++;return;}
   while(i<text.length){value(depth+1);skip();if(text[i++]===']')return;}
  }else if(text[i]==='"')string();
  else while(i<text.length&&![' ',',','}',']','\t','\r','\n'].includes(text[i]))i++;
 }
 value(0);skip();
 if(i!==text.length)throw Error('Invalid JSON structure');
 return result;
}
