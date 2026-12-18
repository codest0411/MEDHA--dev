const scenarios = [
 ["Write a paragraph about life and save it on my desktop.", "Desktop / Life.txt", "Life often changes in small moments. A friend calls on a difficult day, a seed breaks through the soil, or a new skill finally makes sense after weeks of practice. We rarely know which moments will stay with us. Paying attention to them gives us a chance to appreciate what is here while we work toward what comes next.", "Simulate save","The app would save the approved paragraph and check the file contents. No file was written."],
 ["Open it.", "Last saved note", "In this example, Life.txt was the last verified note. The assistant checks that the same file still exists.", "Simulate open","Life.txt would open in a trusted text viewer. No application was launched."],
 ["Explain this screen.", "Allow one snapshot?", "Example scope — a single window showing a calendar. Permission ends after this request.", "Use sample screen","The sample calendar shows two overlapping meetings at 10 AM. No screen was captured."]
];
const get = s => document.querySelector(s);
const buttons = [...document.querySelectorAll('#options button')];
let choice = 0;
function show(i,done=false){
 choice=i;
 const [command,title,detail,action,result]=scenarios[i];
 buttons.forEach((b,n)=>b.setAttribute('aria-pressed',String(n===i)));
 get('blockquote').textContent='“'+command+'”';
 get('h2').textContent=done?'Simulation complete':title;
 get('#detail').textContent=done?result:detail;
 get('#go').textContent=done?'Replay':action;
 get('#go').onclick=()=>show(i,!done);
}
buttons.forEach((b,i)=>b.onclick=()=>show(i));
get('#reset').onclick=()=>show(choice);
show(0);
