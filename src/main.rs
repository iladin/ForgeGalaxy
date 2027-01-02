use std::io::{self, Write};
#[cfg(any(test,target_arch="wasm32"))] mod save;
mod rival;
const N: usize = 25;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Good { Ore, Metal, Parts, Energy }
impl Good { fn parse(s: &str)->Option<Self>{match s {"ore"=>Some(Self::Ore),"metal"=>Some(Self::Metal),"parts"=>Some(Self::Parts),"energy"=>Some(Self::Energy),_=>None}} }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plant { Solar, Refinery, Assembler, Market, Yard }
impl Plant { fn parse(s:&str)->Option<Self>{match s {"solar"=>Some(Self::Solar),"refinery"=>Some(Self::Refinery),"assembler"=>Some(Self::Assembler),"market"=>Some(Self::Market),"yard"=>Some(Self::Yard),_=>None}} }
#[derive(Clone, Debug)]
struct Sector { policies:[Option<(u64,u64)>;4], reserve:Option<u64>, defense:u64, siege:u64, ore:u64, owner:Option<usize>, stock:[u64;4], plants:Vec<Plant> }
#[derive(Clone, Copy, Debug)]
enum Order { Mine(usize,usize), Haul(Good,usize,usize), Attack(usize), Move(usize), Idle }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class { Freighter, Fighter, Frigate, Destroyer }
impl Class {fn stats(self)->(u64,u64,u64,u64,u64){match self{Self::Freighter=>(100,20,0,50,5),Self::Fighter=>(60,30,12,70,8),Self::Frigate=>(150,80,25,150,15),Self::Destroyer=>(300,150,45,300,30)}} fn parse(s:&str)->Option<Self>{match s{"freighter"=>Some(Self::Freighter),"fighter"=>Some(Self::Fighter),"frigate"=>Some(Self::Frigate),"destroyer"=>Some(Self::Destroyer),_=>None}}}
#[derive(Clone, Debug)]
struct Ship { armor:u64, weapon:u64, class: Class, hull:u64, shield:u64, owner:usize, pos:usize, cargo:Option<(Good,u64)>, order:Order, delivering:bool }
#[derive(Clone, Copy, Debug)]
enum Program { Merchant, Network, Mine(usize), Supply(Good,usize,u64), Engage, Move(usize), Script(usize) }
#[derive(Clone, Copy, Debug)]
enum Instruction { Mine(usize), Supply(Good,usize,u64), IfStock(Good,usize,u64,usize), Engage, Move(usize), Jump(usize), Wait }
#[derive(Clone, Debug)]
struct Script { code: Vec<Instruction>, pc: usize }
impl Script {
 fn parse(source:&str)->Result<Self,String>{
 let mut code=Vec::new();
 for line in source.split(';'){let p:Vec<_>=line.split_whitespace().collect();let n=|i:usize|p.get(i).ok_or("missing operand")?.parse::<usize>().map_err(|_|"invalid operand");let good=|i:usize|Good::parse(p.get(i).ok_or("missing good")?).ok_or("invalid good");
 let op=match p.as_slice(){["mine",_]=>Instruction::Mine(n(1)?),["supply",_,_,_]=>Instruction::Supply(good(1)?,n(2)?,n(3)? as u64),["ifstock",_,_,_,_]=>Instruction::IfStock(good(1)?,n(2)?,n(3)? as u64,n(4)?),["jump",_]=>Instruction::Jump(n(1)?),["engage"]=>Instruction::Engage,["move",_]=>Instruction::Move(n(1)?),["wait"]=>Instruction::Wait,[]=>continue,_=>return Err("invalid instruction".into())};code.push(op);if code.len()>64{return Err("maximum 64 instructions".into())}}
 if code.is_empty(){return Err("empty script".into())}for op in &code{match *op{Instruction::Jump(j)|Instruction::IfStock(_,_,_,j) if j>=code.len()=>return Err("invalid jump target".into()),_=>{}}}Ok(Self{code,pc:0})
 }
 fn next(&mut self,sectors:&[Sector])->Option<Program>{for _ in 0..32{let op=self.code[self.pc];self.pc=(self.pc+1)%self.code.len();match op{Instruction::Mine(h)=>return Some(Program::Mine(h)),Instruction::Supply(g,h,n)=>return Some(Program::Supply(g,h,n)),Instruction::Engage=>return Some(Program::Engage),Instruction::Move(p)=>return Some(Program::Move(p)),Instruction::Wait=>return None,Instruction::Jump(j)=>self.pc=j,Instruction::IfStock(g,h,n,j)=>{if sectors.get(h).is_some_and(|s|s.stock[g as usize]<n){self.pc=j;}}}}None}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Formation { Line, Screen, Wedge }
struct Galaxy { legacy:bool, delivered:[u64;4], market_price:u64, commodity_prices:[u64;4], formations:Vec<Formation>, fleets: Vec<Vec<usize>>, scripts: Vec<Option<Script>>, programs: Vec<Option<Program>>, sectors:Vec<Sector>, ships:Vec<Ship>, credits:[u64;2], tick:u64 }
fn ship(owner:usize,pos:usize,order:Order)->Ship { Ship{armor:0,weapon:0,class:Class::Freighter,hull:100,shield:20,owner,pos,cargo:None,order,delivering:false} }
fn move_to(pos:usize,target:usize)->usize {if pos%5<target%5 {pos+1} else if pos%5>target%5 {pos-1} else if pos/5<target/5 {pos+5} else if pos/5>target/5 {pos-5} else {pos}}
fn recipe(stock:&mut [u64;4], inputs:&[(Good,u64)], output:Good, amount:u64)->bool {if inputs.iter().any(|&(g,n)|stock[g as usize]<n){return false} for &(g,n) in inputs {stock[g as usize]-=n;} stock[output as usize]+=amount;true}
impl Galaxy {
 fn new()->Self {let mut sectors=(0..N).map(|i|Sector{policies:[None;4],reserve:None,defense:0,siege:0,ore:if i%3==0{1000}else{0},owner:None,stock:[0;4],plants:vec![]}).collect::<Vec<_>>();for (o,p) in [(0,0),(1,24)] {sectors[p].owner=Some(o);sectors[p].plants=vec![Plant::Solar,Plant::Refinery,Plant::Assembler,Plant::Market,Plant::Yard];sectors[p].stock[Good::Parts as usize]=10;} Self{legacy:false,delivered:[0;4],market_price:12,commodity_prices:[3,6,12,2],formations:vec![],fleets:vec![],scripts:vec![None;2],programs:vec![None;2],sectors,ships:vec![ship(0,0,Order::Idle),ship(1,24,Order::Mine(21,24))],credits:[100,100],tick:0}}
 fn step(&mut self){self.tick+=1;
 self.rival_ai();
 self.autopilot();
 self.dispatch_network();
 self.combat();
 if !self.legacy{self.sieges();}
 for (ship_id,s) in self.ships.iter_mut().enumerate() {
 if s.hull==0{continue}
 let (good,from,to,mining)=match s.order {Order::Idle|Order::Attack(_)|Order::Move(_)=>continue,Order::Mine(a,b)=>(Good::Ore,a,b,true),Order::Haul(g,a,b)=>(g,a,b,false)};
 let network=matches!(self.programs[ship_id],Some(Program::Network|Program::Merchant));let i=good as usize;let available=if mining {self.sectors[from].ore}else if network{self.sectors[from].stock[i].saturating_sub(self.sectors[from].policies[i].map_or(20,|(_,high)|high))}else{self.sectors[from].stock[i]};
 let held=s.cargo.map_or(0,|(_,n)|n);
 if held>=20 || (held>0 && available==0){s.delivering=true;}
 if available==0 && held==0 && matches!(self.programs[ship_id],Some(Program::Script(_)|Program::Network|Program::Merchant)){s.order=Order::Idle;continue;}
 let target=if s.delivering{to}else{from};
 if s.pos!=target{s.pos=move_to(s.pos,target);continue}
 if s.delivering {if let Some((g,n))=s.cargo.take(){self.sectors[to].stock[g as usize]+=n;if network{self.delivered[g as usize]+=n;}}s.delivering=false; if matches!(self.programs[ship_id],Some(Program::Script(_)|Program::Network))||(!self.legacy&&matches!(self.programs[ship_id],Some(Program::Merchant))){s.order=Order::Idle;}}
 else {let n=available.min(5).min(20-held);if n>0 {if mining{self.sectors[from].ore-=n;}else{self.sectors[from].stock[good as usize]-=n;}s.cargo=Some((good,held+n));}}
 }
 let mut sales=0u64;for s in &mut self.sectors {if let Some(o)=s.owner {for p in [Plant::Solar,Plant::Refinery,Plant::Assembler,Plant::Market] {for _ in 0..s.plants.iter().filter(|&&x|x==p).count(){match p {Plant::Solar=>s.stock[3]+=8.min(200u64.saturating_sub(s.stock[3])),Plant::Refinery=>{recipe(&mut s.stock,&[(Good::Ore,2),(Good::Energy,1)],Good::Metal,2);},Plant::Assembler=>{recipe(&mut s.stock,&[(Good::Metal,2),(Good::Energy,2)],Good::Parts,1);},Plant::Market=>{if s.policies[2].is_none()&&s.stock[2]>s.reserve.unwrap_or(if o==1{8}else{5}){s.stock[2]-=1;self.credits[o]+=self.market_price;sales+=1;}},Plant::Yard=>{}}}}}}self.market_price=if sales==0{(self.market_price+1).min(24)}else if sales>1{self.market_price.saturating_sub(sales-1).max(4)}else{self.market_price};self.automated_market();
 }
 fn upgrade(&mut self,id:usize,kind:&str)->Result<(),String>{let s=self.ships.get_mut(id).ok_or("unknown ship")?;if s.owner!=0||s.hull==0||self.sectors[s.pos].owner!=Some(0)||!self.sectors[s.pos].plants.contains(&Plant::Yard){return Err("need active owned ship at owned yard".into())}let stat=match kind{"armor"=>&mut s.armor,"weapon" if s.class.stats().2>0=>&mut s.weapon,_=>return Err("invalid upgrade".into())};if *stat>=6||self.credits[0]<30||self.sectors[s.pos].stock[2]<3{return Err("upgrade limit or insufficient resources".into())}self.credits[0]-=30;self.sectors[s.pos].stock[2]-=3;*stat+=2;Ok(())}
 fn rival_ai(&mut self){
 if !self.tick.is_multiple_of(20){return}
 let home=self.sectors.iter().position(|s|s.owner==Some(1)&&s.plants.contains(&Plant::Yard));
 if let Some(p)=home{let (hull,shield,_,cost,parts)=Class::Fighter.stats();let count=self.ships.iter().filter(|s|s.owner==1&&s.hull>0&&s.class==Class::Fighter).count();if count<3&&self.credits[1]>=cost+50&&self.sectors[p].stock[2]>=parts{self.credits[1]-=cost;self.sectors[p].stock[2]-=parts;let mut s=ship(1,p,Order::Idle);s.class=Class::Fighter;s.hull=hull;s.shield=shield;self.ships.push(s);self.programs.push(None);self.scripts.push(None);}}
 let snapshot=self.ships.clone();for s in &mut self.ships{if s.owner!=1||s.hull==0||s.class.stats().2==0{continue}let target=snapshot.iter().enumerate().filter(|(_,e)|e.owner==0&&e.hull>0&&e.class.stats().2>0).min_by_key(|(_,e)|(s.pos%5).abs_diff(e.pos%5)+(s.pos/5).abs_diff(e.pos/5)).map(|(i,_)|i);s.order=target.map_or_else(||home.map_or(Order::Idle,Order::Move),Order::Attack);}
 if !self.legacy{self.rival_strategy();}
 }
 fn fortify(&mut self,p:usize)->Result<(),String>{if !self.owned(p)||self.credits[0]<40||self.sectors[p].stock[2]<5{return Err("need owned sector, 40 credits and 5 parts".into())}self.credits[0]-=40;self.sectors[p].stock[2]-=5;self.sectors[p].defense+=50;Ok(())}
 fn capture(&mut self,p:usize)->Result<(),String>{let sector=self.sectors.get(p).ok_or("invalid sector")?;if sector.owner!=Some(1){return Err("not rival territory".into())}if sector.defense>0||self.ships.iter().any(|s|s.pos==p&&s.owner==1&&s.hull>0){return Err("sector defended".into())}if !self.ships.iter().any(|s|s.pos==p&&s.owner==0&&s.hull>0&&s.class.stats().2>0){return Err("need armed ship in sector".into())}self.sectors[p].owner=Some(0);for (i,s) in self.ships.iter_mut().enumerate(){if s.owner==1 && matches!(s.order,Order::Mine(_,h)|Order::Haul(_,_,h) if h==p){s.order=Order::Idle;self.programs[i]=None;self.scripts[i]=None;}}Ok(())}
 fn fleet_create(&mut self,ids:&[usize])->Result<(),String>{if ids.is_empty(){return Err("empty fleet".into())}let mut members=ids.to_vec();members.sort_unstable();members.dedup();if members.len()!=ids.len()||members.iter().any(|&i|!self.ships.get(i).is_some_and(|s|s.owner==0&&s.hull>0)||self.fleets.iter().any(|f|f.contains(&i))){return Err("invalid, duplicate or already assigned ship".into())}self.fleets.push(members);self.formations.push(Formation::Line);println!("Fleet {} created",self.fleets.len()-1);Ok(())}
 fn fleet_order(&mut self,id:usize,order:Order)->Result<(),String>{let members=self.fleets.get(id).ok_or("unknown fleet")?.clone();let active:Vec<_>=members.into_iter().filter(|&i|self.ships[i].hull>0).collect();if active.is_empty(){return Err("no active ships".into())}if active.iter().any(|&i|self.ships[i].cargo.is_some() || (matches!(order,Order::Attack(_))&&self.ships[i].class.stats().2==0)){return Err("fleet contains loaded or unarmed ships".into())}for i in active{self.order(i,order)?;}Ok(())}
 fn formation(&mut self,id:usize,kind:&str)->Result<(),String>{let f=self.formations.get_mut(id).ok_or("unknown fleet")?;*f=match kind{"line"=>Formation::Line,"screen"=>Formation::Screen,"wedge"=>Formation::Wedge,_=>return Err("unknown formation".into())};Ok(())}
 fn combat(&mut self){
 let snapshot=self.ships.clone();let mut damage=vec![0u64;snapshot.len()];let mut bonus=vec![0u64;snapshot.len()];let mut cover=vec![0u64;snapshot.len()];for (members,formation) in self.fleets.iter().zip(&self.formations){for &i in members{let s=&snapshot[i];if s.hull==0{continue}let allies=members.iter().filter(|&&j|j!=i&&snapshot[j].hull>0&&snapshot[j].pos==s.pos&&snapshot[j].class.stats().2>0).count();if allies>0{match formation{Formation::Line=>{},Formation::Screen=>cover[i]=2,Formation::Wedge=>if s.class.stats().2>0{bonus[i]=2}}}}}
 for (i,s) in self.ships.iter_mut().enumerate(){if s.hull==0{continue}if let Order::Move(t)=s.order{ s.pos=move_to(s.pos,t);if s.pos==t{s.order=Order::Idle;} }else if let Order::Attack(t)=s.order{if let Some(enemy)=snapshot.get(t).filter(|e|e.hull>0 && e.owner!=s.owner){if s.pos==enemy.pos{damage[t]+=s.class.stats().2+s.weapon+bonus[i];}else{s.pos=move_to(s.pos,enemy.pos);}}else{s.order=Order::Idle;}}else if s.class.stats().2>0{if let Some((t,_))=snapshot.iter().enumerate().find(|(_,e)|e.hull>0 && e.owner!=s.owner && e.pos==s.pos){damage[t]+=s.class.stats().2+s.weapon+bonus[i];}}let _=i;}
 for (p,sector) in self.sectors.iter_mut().enumerate(){if let Some(owner)=sector.owner{if sector.defense>0{let mut attack=0u64;for (i,s) in snapshot.iter().enumerate(){if s.hull>0&&s.owner!=owner&&s.pos==p{attack+=s.class.stats().2+s.weapon;damage[i]+=5;}}sector.defense=sector.defense.saturating_sub(attack);}}}
 for (i,s) in self.ships.iter_mut().enumerate(){if s.hull==0{continue}let hit=damage[i].saturating_sub(cover[i]);if hit==0{s.shield=(s.shield+2).min(s.class.stats().1);}else{let absorbed=s.shield.min(hit);s.shield-=absorbed;s.hull=s.hull.saturating_sub((hit-absorbed).saturating_sub(s.armor));if s.hull==0{s.cargo=None;s.order=Order::Idle;s.delivering=false;self.programs[i]=None;self.scripts[i]=None;}}}
 }
 fn autopilot(&mut self){
 let snapshot=self.ships.clone();
 for (id,s) in self.ships.iter_mut().enumerate(){
 if s.hull==0 || s.cargo.is_some(){continue}
 if matches!(self.programs[id],Some(Program::Script(_))) && !matches!(s.order,Order::Idle){continue}
 let distance=|i:usize| (s.pos%5).abs_diff(i%5)+(s.pos/5).abs_diff(i/5);
 let active=match self.programs[id]{Some(Program::Script(i))=>{s.order=Order::Idle;self.scripts[i].as_mut().and_then(|vm|vm.next(&self.sectors))},p=>p};
 match active {
 Some(Program::Mine(home))=>{
 let target=self.sectors.iter().enumerate().filter(|(i,x)|*i!=home && x.ore>0 && x.owner!=Some(1)).min_by_key(|(i,_)|distance(*i)).map(|(i,_)|i);
 s.order=target.map_or(Order::Idle,|i|Order::Mine(i,home));s.delivering=false;
 },
 Some(Program::Supply(g,home,reserve))=>{
 let target=if self.sectors[home].stock[g as usize]<reserve {
 self.sectors.iter().enumerate().filter(|(i,x)|*i!=home && x.owner==Some(s.owner) && x.stock[g as usize]>=20).min_by_key(|(i,_)|distance(*i)).map(|(i,_)|i)
 }else{None};
 s.order=target.map_or(Order::Idle,|i|Order::Haul(g,i,home));s.delivering=false;
 },Some(Program::Engage)=>{if s.class.stats().2>0{s.order=snapshot.iter().enumerate().filter(|(_,e)|e.owner!=s.owner&&e.hull>0).min_by_key(|(_,e)|distance(e.pos)).map_or(Order::Idle,|(i,_)|Order::Attack(i));}},Some(Program::Move(p))=>s.order=Order::Move(p),Some(Program::Network|Program::Merchant)|Some(Program::Script(_))|None=>{}
 }
 }}
 fn auto(&mut self,id:usize,home:usize)->Result<(),String>{self.program(id,Program::Mine(home))}
 fn program(&mut self,id:usize,p:Program)->Result<(),String>{
 let home=match p{Program::Mine(h)|Program::Supply(_,h,_)=>h,Program::Merchant|Program::Network|Program::Script(_)|Program::Engage|Program::Move(_)=>return Err("use script command".into())};
 if !self.owned(home){return Err("home must be owned".into())}
 self.order(id,Order::Idle)?;self.programs[id]=Some(p);Ok(())
 }
 fn script(&mut self,id:usize,source:&str)->Result<(),String>{let vm=Script::parse(source)?;for op in &vm.code{match *op{Instruction::Move(p) if p>=N=>return Err("invalid sector".into()),Instruction::Engage if !self.ships.get(id).is_some_and(|s|s.class.stats().2>0)=>return Err("engage requires armed ship".into()),Instruction::Mine(h)|Instruction::Supply(_,h,_)|Instruction::IfStock(_,h,_,_) if !self.owned(h)=>return Err("script sectors must be owned".into()),_=>{}}}self.order(id,Order::Idle)?;self.scripts[id]=Some(vm);self.programs[id]=Some(Program::Script(id));Ok(())}
 fn dispatch_network(&mut self){
 for id in 0..self.ships.len(){let s=&self.ships[id];if s.hull==0||s.owner!=0||s.cargo.is_some()||!matches!(s.order,Order::Idle)||!matches!(self.programs[id],Some(Program::Network|Program::Merchant)){continue}
 let merchant=matches!(self.programs[id],Some(Program::Merchant));let mut best=None;
 for (to,dest) in self.sectors.iter().enumerate(){if dest.owner!=Some(0){continue}
 for (i,good) in [Good::Ore,Good::Metal,Good::Parts,Good::Energy].into_iter().enumerate(){let Some((low,_))=dest.policies[i] else{continue};if dest.stock[i]>=low||self.ships.iter().any(|v|v.hull>0&&v.owner==0&&matches!(v.order,Order::Haul(g,_,t) if g==good&&t==to)){continue}
 for (from,src) in self.sectors.iter().enumerate(){if from==to||src.owner!=Some(0)||src.stock[i]<=src.policies[i].map_or(20,|(_,high)|high)||self.ships.iter().any(|v|v.hull>0&&v.owner==0&&matches!(v.order,Order::Haul(g,f,_) if g==good&&f==from)){continue}
 let distance=(s.pos%5).abs_diff(from%5)+(s.pos/5).abs_diff(from/5)+(from%5).abs_diff(to%5)+(from/5).abs_diff(to/5);
 let spread=self.local_price(to,good).saturating_sub(self.local_price(from,good));if merchant&&spread==0{continue}let score=if merchant{(spread*1000/(distance as u64+1)) as usize}else{usize::MAX-distance};if best.as_ref().is_none_or(|(d,_)|score>*d){best=Some((score,Order::Haul(good,from,to)));}
 }}}
 if let Some((_,order))=best{self.ships[id].order=order;self.ships[id].delivering=false;}
 }
 }
 fn automated_market(&mut self){
 for p in 0..self.sectors.len(){if !self.owned(p)||!self.sectors[p].plants.contains(&Plant::Market){continue}
 for (i,good) in [Good::Ore,Good::Metal,Good::Parts,Good::Energy].into_iter().enumerate(){
 if let Some((low,high))=self.sectors[p].policies[i]{let stock=self.sectors[p].stock[i];let price=self.local_price(p,good);
 if stock<low{if self.ships.iter().any(|s|s.owner==0&&s.hull>0&&matches!(s.order,Order::Haul(g,_,t) if g==good&&t==p)){continue}let n=(low-stock).min(5).min(self.credits[0].saturating_sub(50)/price);if n>0{let _=self.trade(p,good,n,"buy");}}
 else if stock>high{if self.ships.iter().any(|s|s.owner==0&&s.hull>0&&matches!(s.order,Order::Haul(g,f,_) if g==good&&f==p)){continue}let n=(stock-high).min(5);let _=self.trade(p,good,n,"sell");}
 }}}
 }
 fn local_price(&self,p:usize,good:Good)->u64{let i=good as usize;let base=if i==2{self.market_price}else{self.commodity_prices[i]};let stock=self.sectors[p].stock[i];let Some((low,high))=self.sectors[p].policies[i] else{return base};if stock<low{(base+2).min([6,12,24,4][i])}else if stock>high{base.saturating_sub(2).max([1,2,4,1][i])}else{base}}
 fn trade(&mut self,p:usize,good:Good,n:u64,side:&str)->Result<(),String>{
 if !self.owned(p)||!self.sectors[p].plants.contains(&Plant::Market)||n==0||n>10000{return Err("need owned market and amount 1..10000".into())}
 let i=good as usize;let price=self.local_price(p,good);let cost=price*n;
 match side {"buy"=>{if self.credits[0]<cost{return Err("insufficient credits".into())}let stock=self.sectors[p].stock[i].checked_add(n).ok_or("stock overflow")?;self.credits[0]-=cost;self.sectors[p].stock[i]=stock;},"sell"=>{if self.sectors[p].stock[i]<n{return Err("insufficient stock".into())}let credits=self.credits[0].checked_add(cost).ok_or("credit overflow")?;self.sectors[p].stock[i]-=n;self.credits[0]=credits;},_=>return Err("trade requires buy or sell".into())}
 let lo=[1,2,4,1][i];let hi=[6,12,24,4][i];let base=if i==2{self.market_price}else{self.commodity_prices[i]};let next=if side=="buy"{(base+1).min(hi)}else{base.saturating_sub(1).max(lo)};if i==2{self.market_price=next;}else{self.commodity_prices[i]=next;}Ok(())
 }
 fn owned(&self,p:usize)->bool{self.sectors.get(p).and_then(|s|s.owner)==Some(0)}
 fn order(&mut self,id:usize,order:Order)->Result<(),String>{match order {Order::Mine(a,b) if a<N && a!=b && self.owned(b)=>{},Order::Haul(_,a,b) if a!=b && self.owned(a)&&self.owned(b)=>{},Order::Move(t) if t<N=>{},Order::Attack(t) if self.ships.get(t).is_some_and(|s|s.owner!=0 && s.hull>0)=>{},Order::Idle=>{},_=>return Err("invalid route or ownership".into())}let s=self.ships.get_mut(id).ok_or("unknown ship")?;if s.owner!=0 || s.hull==0{return Err("not your active ship".into())}if matches!(order,Order::Attack(_)) && s.class.stats().2==0{return Err("ship is unarmed".into())}if s.cargo.is_some(){return Err("unload cargo first at an owned sector".into())}s.order=order;s.delivering=false;self.programs[id]=None;self.scripts[id]=None;Ok(())}
 fn unload(&mut self,id:usize)->Result<(),String>{let s=self.ships.get_mut(id).ok_or("unknown ship")?;if s.hull==0||s.owner!=0||self.sectors[s.pos].owner!=Some(0){return Err("must be your ship at your sector".into())}if let Some((g,n))=s.cargo.take(){self.sectors[s.pos].stock[g as usize]+=n;}s.delivering=false;s.order=Order::Idle;self.programs[id]=None;self.scripts[id]=None;Ok(())}
 fn build(&mut self,p:usize)->Result<(),String>{let s=self.sectors.get_mut(p).ok_or("invalid sector")?;if s.owner.is_some()||self.credits[0]<80{return Err("occupied or need 80 credits".into())}self.credits[0]-=80;s.owner=Some(0);s.plants.push(Plant::Solar);Ok(())}
 fn install(&mut self,p:usize,plant:Plant)->Result<(),String>{if !self.owned(p)||self.credits[0]<30{return Err("need owned sector and 30 credits".into())}self.credits[0]-=30;self.sectors[p].plants.push(plant);Ok(())}
 fn buy(&mut self,p:usize)->Result<(),String>{self.buy_class(p,Class::Freighter)}
 fn buy_class(&mut self,p:usize,class:Class)->Result<(),String>{let (hull,shield,_,cost,parts)=class.stats();if !self.owned(p)||self.credits[0]<cost||!self.sectors[p].plants.contains(&Plant::Yard)||self.sectors[p].stock[2]<parts{return Err("need owned yard and sufficient credits and parts".into())}self.credits[0]-=cost;self.sectors[p].stock[2]-=parts;let mut vessel=ship(0,p,Order::Idle);vessel.class=class;vessel.hull=hull;vessel.shield=shield;self.ships.push(vessel);self.programs.push(None);self.scripts.push(None);Ok(())}
 fn show(&self){println!("Tick {} | Credits {} | Rival {}",self.tick,self.credits[0],self.credits[1]);for (i,s) in self.sectors.iter().enumerate(){let c=match s.owner{Some(0)=>'F',Some(1)=>'R',_ if s.ore>0=>'o',_=>'.'};print!("{i:02}{c} ");if i%5==4{println!();}}for(i,s)in self.ships.iter().enumerate(){println!("Ship {i}: {:?} hull {} shield {} armor {} weapon bonus {} faction {} sector {} cargo {:?} {:?}",s.class,s.hull,s.shield,s.armor,s.weapon,s.owner,s.pos,s.cargo,s.order);}}
 fn inspect(&self,p:usize)->Result<(),String>{let s=self.sectors.get(p).ok_or("invalid sector")?;println!("Regional indicative prices: {:?}",[Good::Ore,Good::Metal,Good::Parts,Good::Energy].map(|good|self.local_price(p,good)));println!("Sector {p}: defense {}, siege {}/{}, owner {:?}, deposit {}, ore {}, metal {}, parts {}, energy {}, plants {:?}",s.defense,s.siege,rival::SIEGE_TICKS,s.owner,s.ore,s.stock[0],s.stock[1],s.stock[2],s.stock[3],s.plants);Ok(())}
}
fn command(g:&mut Galaxy,p:&[&str])->Result<(),String>{let num=|i:usize|p.get(i).ok_or("missing argument".to_string())?.parse::<usize>().map_err(|_|"invalid number".to_string());match p { ["merchant",_]|["network",_]=>{let id=num(1)?;if !g.ships.get(id).is_some_and(|s|s.class==Class::Freighter){return Err("automation requires freighter".into())}g.order(id,Order::Idle)?;g.programs[id]=Some(if p[0]=="merchant"{Program::Merchant}else{Program::Network});},["policy",_,good,_,_]=>{let sector=num(1)?;let i=Good::parse(good).ok_or("unknown good")? as usize;let low=num(3)? as u64;let high=num(4)? as u64;if !g.owned(sector)||low>high||high>10000{return Err("policy requires owned sector and 0 <= low <= high <= 10000".into())}g.sectors[sector].policies[i]=Some((low,high));},["policy",_,good,"off"]=>{let sector=num(1)?;let i=Good::parse(good).ok_or("unknown good")? as usize;if !g.owned(sector){return Err("need owned sector".into())}g.sectors[sector].policies[i]=None;},["trade",side,_,good,_]=>{let sector=num(2)?;let good=Good::parse(good).ok_or("unknown good")?;g.trade(sector,good,num(4)? as u64,side)?;},["reserve",_,_]=>{let sector=num(1)?;let amount=num(2)?;if !g.owned(sector)||amount>10000{return Err("reserve requires owned sector and amount 0..10000".into())}g.sectors[sector].reserve=Some(amount as u64);},["map"]=>g.show(),["upgrade",_,kind]=>g.upgrade(num(1)?,kind)?,["capture",_]=>g.capture(num(1)?)?,["fortify",_]=>g.fortify(num(1)?)?,["fleet", "create", rest @ ..]=>{let ids=rest.iter().map(|x|x.parse::<usize>()).collect::<Result<Vec<_>,_>>().map_err(|_|"invalid ship ID")?;g.fleet_create(&ids)?;},["fleet","list"]=>println!("{:?}",g.fleets.iter().zip(&g.formations).collect::<Vec<_>>()),["fleet","formation",_,kind]=>g.formation(num(2)?,kind)?,["fleet","attack",_,_]=>g.fleet_order(num(2)?,Order::Attack(num(3)?))?,["fleet","move",_,_]=>g.fleet_order(num(2)?,Order::Move(num(3)?))?,["move",_,_]=>g.order(num(1)?,Order::Move(num(2)?))?,["attack",_,_]=>g.order(num(1)?,Order::Attack(num(2)?))?,["script",_,rest @ ..]=>g.script(num(1)?,&rest.join(" "))?,["auto",_,_]=>g.auto(num(1)?,num(2)?)?,["supply",_,good,_,_]=>g.program(num(1)?,Program::Supply(Good::parse(good).ok_or("unknown good")?,num(3)?,num(4)? as u64))?,["program",_]=>{let id=num(1)?;println!("{:?}",g.programs.get(id).ok_or("unknown ship")?);if let Some(vm)=&g.scripts[id]{println!("PC {} | {:?}",vm.pc,vm.code);}},["inspect",_]=>g.inspect(num(1)?)?,["route",_,_,_]=>g.order(num(1)?,Order::Mine(num(2)?,num(3)?))?,["haul",_,good,_,_]=>g.order(num(1)?,Order::Haul(Good::parse(good).ok_or("unknown good")?,num(3)?,num(4)?))?,["idle",_]=>g.order(num(1)?,Order::Idle)?,["unload",_]=>g.unload(num(1)?)?,["build",_]=>g.build(num(1)?)?,["install",_,plant]=>g.install(num(1)?,Plant::parse(plant).ok_or("unknown plant")?)?,["buy",_]=>g.buy(num(1)?)?,["buy",_,class]=>g.buy_class(num(1)?,Class::parse(class).ok_or("unknown class")?)?,["tick",_]=>{let n=num(1)?;if n>10000{return Err("maximum 10000 ticks".into())}for _ in 0..n{g.step()}g.show();},["help"]=>println!("map | network SHIP | merchant SHIP | policy SECTOR GOOD LOW HIGH | policy SECTOR GOOD off | trade buy/sell SECTOR GOOD AMOUNT | reserve SECTOR PARTS | upgrade SHIP armor/weapon | capture SECTOR | fortify SECTOR | fleet create SHIPS... | fleet list | fleet formation FLEET line/screen/wedge | fleet attack FLEET TARGET | fleet move FLEET SECTOR | move SHIP SECTOR | attack SHIP TARGET | script SHIP INSTRUCTIONS | auto SHIP HOME | supply SHIP GOOD HOME RESERVE | program SHIP | inspect SECTOR | route SHIP MINE HOME | haul SHIP GOOD FROM TO | idle SHIP | unload SHIP | build SECTOR | install SECTOR PLANT | buy SECTOR [CLASS] | tick N | quit"),[]=>{},_=>return Err("unknown command or arguments; try help".into())}Ok(())}
fn main(){let mut g=Galaxy::new();println!("ForgeGalaxy v0.4-dev | help for commands");g.show();loop{print!("> ");let _=io::stdout().flush();let mut line=String::new();if io::stdin().read_line(&mut line).unwrap_or(0)==0{break}let p:Vec<_>=line.split_whitespace().collect();if p==["quit"]{break}if let Err(e)=command(&mut g,&p){println!("{e}");}}}
#[cfg(test)]mod tests{use super::*;#[test]fn economy(){let mut g=Galaxy::new();g.order(0,Order::Mine(3,0)).unwrap();for _ in 0..100{g.step()}assert!(g.credits[0]>100);assert!(g.credits[1]>100);assert!(g.sectors[3].ore<1000);}#[test]fn recipe_atomic(){let mut s=[2,0,0,0];assert!(!recipe(&mut s,&[(Good::Ore,2),(Good::Energy,1)],Good::Metal,2));assert_eq!(s,[2,0,0,0]);}#[test]fn ownership(){let mut g=Galaxy::new();assert!(g.order(1,Order::Mine(3,0)).is_err());assert!(g.build(24).is_err());assert!(g.install(24,Plant::Yard).is_err());}#[test]fn yard(){let mut g=Galaxy::new();g.buy(0).unwrap();assert_eq!(g.sectors[0].stock[2],5);assert_eq!(g.credits[0],50);}#[test]fn hauling(){let mut g=Galaxy::new();g.build(1).unwrap();g.sectors[0].stock[1]=20;g.sectors[0].plants.clear();g.order(0,Order::Haul(Good::Metal,0,1)).unwrap();for _ in 0..7{g.step()}assert_eq!(g.sectors[1].stock[1],20);}#[test]fn deterministic(){let mut a=Galaxy::new();let mut b=Galaxy::new();for _ in 0..100{a.step();b.step()}assert_eq!(a.credits,b.credits);assert_eq!(format!("{:?}",a.sectors),format!("{:?}",b.sectors));}}

#[cfg(test)] mod autonomy_tests {use super::*; #[test] fn autonomous_miner(){let mut g=Galaxy::new();g.auto(0,0).unwrap();for _ in 0..100{g.step();}assert!(g.credits[0]>100);assert!(g.sectors[3].ore<1000 || g.sectors[6].ore<1000); } #[test] fn rejects_enemy_home(){let mut g=Galaxy::new();assert!(g.auto(0,24).is_err());assert!(g.auto(1,0).is_err());} #[test] fn manual_override(){let mut g=Galaxy::new();g.auto(0,0).unwrap();g.order(0,Order::Idle).unwrap();assert!(g.programs[0].is_none());}}

#[cfg(test)] mod supply_tests {use super::*;
#[test] fn supplies_owned_colony(){let mut g=Galaxy::new();g.build(1).unwrap();g.sectors[0].plants.clear();g.sectors[0].stock[1]=40;g.program(0,Program::Supply(Good::Metal,1,20)).unwrap();for _ in 0..30{g.step()}assert_eq!(g.sectors[1].stock[1],20);assert_eq!(g.sectors[0].stock[1],20);}
#[test] fn never_steals(){let mut g=Galaxy::new();g.sectors[24].stock[1]=100;g.program(0,Program::Supply(Good::Metal,0,20)).unwrap();g.step();assert!(matches!(g.ships[0].order,Order::Idle));}
}

#[cfg(test)] mod vm_tests {use super::*;
#[test] fn bounded_loop(){let mut vm=Script::parse("jump 0").unwrap();assert!(vm.next(&[]).is_none());}
#[test] fn invalid_jump(){assert!(Script::parse("jump 1").is_err());}
#[test] fn conditional(){let g=Galaxy::new();let mut vm=Script::parse("ifstock metal 0 10 2;wait;mine 0").unwrap();assert!(matches!(vm.next(&g.sectors),Some(Program::Mine(0))));}
#[test] fn rejects_foreign_sector(){let mut g=Galaxy::new();assert!(g.script(0,"mine 24").is_err());}
#[test] fn scripted_mining(){let mut g=Galaxy::new();g.script(0,"mine 0").unwrap();for _ in 0..100{g.step()}assert!(g.sectors.iter().enumerate().any(|(i,s)|i!=0 && i!=21 && i%3==0 && s.ore<1000));}
}

#[cfg(test)] mod mission_tests {use super::*;
#[test] fn script_completes_trip_before_wait(){let mut g=Galaxy::new();g.sectors[0].plants.clear();g.script(0,"mine 0;wait;jump 1").unwrap();for _ in 0..40{g.step()}assert_eq!(g.sectors[0].stock[0],20);assert!(g.ships[0].cargo.is_none());}
}

#[cfg(test)] mod class_tests {use super::*;#[test] fn fighter_purchase(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();assert_eq!(g.ships[2].class,Class::Fighter);assert_eq!(g.ships[2].shield,30);assert_eq!(g.credits[0],30);assert_eq!(g.sectors[0].stock[2],2);}#[test] fn expensive_ship_atomic(){let mut g=Galaxy::new();assert!(g.buy_class(0,Class::Destroyer).is_err());assert_eq!(g.credits[0],100);assert_eq!(g.ships.len(),2);}}

#[cfg(test)] mod combat_tests {use super::*;
#[test] fn attack_destroys_enemy(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();g.ships[1].pos=0;g.ships[1].order=Order::Idle;g.order(2,Order::Attack(1)).unwrap();g.combat();assert_eq!(g.ships[1].shield,8);assert_eq!(g.ships[1].hull,100);for _ in 0..12{g.combat()}assert_eq!(g.ships[1].hull,0);assert_eq!(g.ships.len(),3);}
#[test] fn rejects_unarmed_and_friendly(){let mut g=Galaxy::new();assert!(g.order(0,Order::Attack(1)).is_err());g.buy_class(0,Class::Fighter).unwrap();assert!(g.order(2,Order::Attack(0)).is_err());}
#[test] fn shields_recover(){let mut g=Galaxy::new();g.ships[0].shield=19;g.combat();assert_eq!(g.ships[0].shield,20);}
}

#[cfg(test)] mod fleet_tests {use super::*;
#[test] fn fleet_moves(){let mut g=Galaxy::new();g.buy(0).unwrap();g.fleet_create(&[0,2]).unwrap();g.fleet_order(0,Order::Move(4)).unwrap();for _ in 0..4{g.step()}assert_eq!(g.ships[0].pos,4);assert_eq!(g.ships[2].pos,4);}
#[test] fn fleet_rejects_duplicates_and_enemy(){let mut g=Galaxy::new();assert!(g.fleet_create(&[0,0]).is_err());assert!(g.fleet_create(&[0,1]).is_err());g.fleet_create(&[0]).unwrap();assert!(g.fleet_create(&[0]).is_err());}
#[test] fn fleet_attack_atomic(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();g.fleet_create(&[0,2]).unwrap();assert!(g.fleet_order(0,Order::Attack(1)).is_err());assert!(matches!(g.ships[2].order,Order::Idle));}
}

#[cfg(test)] mod territory_tests {use super::*;
#[test] fn capture_requires_control(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();assert!(g.capture(24).is_err());g.ships[2].pos=24;assert!(g.capture(24).is_err());g.ships[1].hull=0;g.sectors[24].defense=12;assert!(g.capture(24).is_err());g.combat();assert_eq!(g.sectors[24].defense,0);g.capture(24).unwrap();assert!(g.owned(24));}
#[test] fn fortification_cost(){let mut g=Galaxy::new();g.fortify(0).unwrap();assert_eq!(g.sectors[0].defense,50);assert_eq!(g.credits[0],60);assert_eq!(g.sectors[0].stock[2],5);}
}

#[cfg(test)] mod rival_tests {use super::*;
#[test] fn rival_builds_and_targets(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();g.credits[1]=200;g.sectors[24].stock[2]=20;g.tick=20;g.rival_ai();assert_eq!(g.ships.len(),4);assert_eq!(g.ships[3].owner,1);assert!(matches!(g.ships[3].order,Order::Attack(2)));assert_eq!(g.credits[1],130);assert_eq!(g.sectors[24].stock[2],12);}
#[test] fn rival_respects_budget(){let mut g=Galaxy::new();g.tick=20;g.rival_ai();assert_eq!(g.ships.len(),2);}
}

#[cfg(test)] mod upgrade_tests {use super::*;
#[test] fn armor_reduces_hull_damage(){let mut g=Galaxy::new();g.upgrade(0,"armor").unwrap();g.ships[0].shield=0;g.ships[1].class=Class::Fighter;g.ships[1].pos=0;g.combat();assert_eq!(g.ships[0].hull,90);}
#[test] fn weapon_upgrade_cost_and_limit(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();g.sectors[0].stock[2]=12;g.credits[0]=120;for _ in 0..3{g.upgrade(2,"weapon").unwrap()}assert_eq!(g.ships[2].weapon,6);assert!(g.upgrade(2,"weapon").is_err());assert_eq!(g.credits[0],30);}
}

#[cfg(test)] mod combat_script_tests {use super::*;
#[test] fn engage_selects_enemy(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();g.script(2,"engage;wait").unwrap();g.autopilot();assert!(matches!(g.ships[2].order,Order::Attack(1)));}
#[test] fn script_move_completes(){let mut g=Galaxy::new();g.script(0,"move 4;wait;jump 1").unwrap();for _ in 0..10{g.step()}assert_eq!(g.ships[0].pos,4);assert!(matches!(g.ships[0].order,Order::Idle));}
#[test] fn rejects_invalid_combat_script(){let mut g=Galaxy::new();assert!(g.script(0,"engage").is_err());assert!(g.script(0,"move 25").is_err());}
}

#[cfg(test)] mod formation_tests {use super::*;
#[test] fn wedge_requires_cohesion(){let mut g=Galaxy::new();g.buy_class(0,Class::Fighter).unwrap();g.credits[0]=100;g.sectors[0].stock[2]=10;g.buy_class(0,Class::Fighter).unwrap();g.fleet_create(&[2,3]).unwrap();g.formation(0,"wedge").unwrap();g.ships[1].pos=0;g.combat();assert_eq!(g.ships[1].hull,92);}
#[test] fn invalid_formation(){let mut g=Galaxy::new();g.fleet_create(&[0]).unwrap();assert!(g.formation(0,"bad").is_err());assert_eq!(g.formations[0],Formation::Line);}
}

#[cfg(target_arch="wasm32")]
mod browser {
 use super::*;
 use std::cell::RefCell;
 thread_local! {static GAME:RefCell<Galaxy>=RefCell::new(Galaxy::new());static INPUT:RefCell<[u8;8192]>=const{RefCell::new([0;8192])};static LOAD:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};static OUTPUT:RefCell<String>=const{RefCell::new(String::new())};}
 #[no_mangle] pub extern "C" fn input_ptr()->*mut u8{INPUT.with(|b|b.borrow_mut().as_mut_ptr())}
 #[no_mangle] pub extern "C" fn output_ptr()->*const u8{OUTPUT.with(|b|b.borrow().as_ptr())}
 #[no_mangle] pub extern "C" fn output_len()->usize{OUTPUT.with(|b|b.borrow().len())}
 #[no_mangle] pub extern "C" fn run_command(len:usize){let result=INPUT.with(|b|{let b=b.borrow();let line=std::str::from_utf8(&b[..len.min(8192)]).unwrap_or("");GAME.with(|g|command(&mut g.borrow_mut(),&line.split_whitespace().collect::<Vec<_>>()))});OUTPUT.with(|b|*b.borrow_mut()=result.err().unwrap_or_else(||"OK".into()));}
 // Version 1 saves are command lists, replayed under the rules they were recorded with (legacy=1).
 #[no_mangle] pub extern "C" fn new_game(legacy:u32){GAME.with(|g|{let mut n=Galaxy::new();n.legacy=legacy!=0;*g.borrow_mut()=n;});}
 #[no_mangle] pub extern "C" fn finish_replay(){GAME.with(|g|g.borrow_mut().legacy=false);}
 #[no_mangle] pub extern "C" fn save_game(){GAME.with(|g|OUTPUT.with(|b|*b.borrow_mut()=save::write(&g.borrow())));}
 #[no_mangle] pub extern "C" fn load_ptr(len:usize)->*mut u8{LOAD.with(|b|{let mut b=b.borrow_mut();b.clear();b.resize(len,0);b.as_mut_ptr()})}
 #[no_mangle] pub extern "C" fn load_game(){let result=LOAD.with(|b|std::str::from_utf8(&b.borrow()).map_err(|_|"save is not text".to_string()).and_then(save::read));let message=match result{Ok(n)=>{GAME.with(|g|*g.borrow_mut()=n);"OK".into()},Err(e)=>e};OUTPUT.with(|b|*b.borrow_mut()=message);}
 #[no_mangle] pub extern "C" fn state(){GAME.with(|g|{let g=g.borrow();let sectors=g.sectors.iter().map(|s|format!("[{},{},{},{},{},{},{},{}]",s.owner.map_or(-1,|o|o as i32),s.ore,s.defense,s.stock[0],s.stock[1],s.stock[2],s.stock[3],s.siege)).collect::<Vec<_>>().join(",");let local_prices=(0..g.sectors.len()).map(|p|format!("{:?}",[Good::Ore,Good::Metal,Good::Parts,Good::Energy].map(|good|g.local_price(p,good)))).collect::<Vec<_>>().join(",");let policies=g.sectors.iter().map(|s|format!("[{}]",s.policies.iter().map(|p|p.map_or("null".to_string(),|(lo,hi)|format!("[{lo},{hi}]"))).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(",");let logistics=g.ships.iter().enumerate().filter(|(i,s)|s.owner==0&&s.hull>0&&matches!(g.programs[*i],Some(Program::Network|Program::Merchant))).map(|(i,s)|{let route=match s.order{Order::Haul(g,f,t)=>format!("[{},{},{}]",g as usize,f,t),_=>"null".into()};format!("[{i},{route},{},{}]",s.cargo.map_or(0,|(_,n)|n),matches!(g.programs[i],Some(Program::Merchant)))}).collect::<Vec<_>>().join(",");let ships=g.ships.iter().enumerate().map(|(i,s)|format!("[{},{},{},{},{},\"{:?}\",\"{:?}\"]",i,s.owner,s.pos,s.hull,s.shield,s.class,s.order)).collect::<Vec<_>>().join(",");OUTPUT.with(|b|*b.borrow_mut()=format!("{{\"next_raid\":{},\"tick\":{},\"credits\":{},\"rival\":{},\"price\":{},\"prices\":[{},{},{},{}],\"delivered\":{:?},\"logistics\":[{}],\"local_prices\":[{}],\"policies\":[{}],\"sectors\":[{}],\"ships\":[{}]}}",g.next_raid(),g.tick,g.credits[0],g.credits[1],g.market_price,g.commodity_prices[0],g.commodity_prices[1],g.market_price,g.commodity_prices[3],g.delivered,logistics,local_prices,policies,sectors,ships));});}
}

#[cfg(test)] mod market_reserve_tests {use super::*;#[test] fn rival_market_preserves_fighter_parts(){let mut g=Galaxy::new();g.sectors[24].stock[2]=8;g.step();assert_eq!(g.sectors[24].stock[2],8);}}

#[cfg(test)] mod player_reserve_tests {use super::*;#[test] fn configurable_reserve(){let mut g=Galaxy::new();command(&mut g,&["reserve","0","30"]).unwrap();g.step();assert_eq!(g.sectors[0].stock[2],10);assert!(command(&mut g,&["reserve","24","30"]).is_err());command(&mut g,&["reserve","0","0"]).unwrap();g.step();assert_eq!(g.sectors[0].stock[2],9);}}

#[cfg(test)] mod market_price_tests {use super::*;#[test] fn price_reacts_to_supply(){let mut g=Galaxy::new();g.step();assert_eq!(g.market_price,11);for s in &mut g.sectors{s.plants.clear();}for _ in 0..50{g.step()}assert_eq!(g.market_price,24);}}

#[cfg(test)] mod commodity_trade_tests {use super::*;
#[test] fn buy_sell_and_independent_prices(){let mut g=Galaxy::new();command(&mut g,&["trade","buy","0","ore","5"]).unwrap();assert_eq!(g.credits[0],85);assert_eq!(g.sectors[0].stock[0],5);assert_eq!(g.commodity_prices,[4,6,12,2]);command(&mut g,&["trade","sell","0","ore","2"]).unwrap();assert_eq!(g.credits[0],93);assert_eq!(g.sectors[0].stock[0],3);assert_eq!(g.commodity_prices[0],3);}
#[test] fn rejected_trades_are_atomic(){let mut g=Galaxy::new();for cmd in [["trade","buy","24","ore","1"],["trade","buy","0","parts","100"],["trade","sell","0","metal","1"],["trade","buy","0","ore","0"]]{assert!(command(&mut g,&cmd).is_err());}assert_eq!(g.credits[0],100);assert_eq!(g.sectors[0].stock,[0,0,10,0]);assert_eq!(g.commodity_prices,[3,6,12,2]);}
}

#[cfg(test)] mod industrial_policy_tests {use super::*;
#[test] fn replenishes_and_exports(){let mut g=Galaxy::new();command(&mut g,&["policy","0","ore","10","20"]).unwrap();g.automated_market();assert_eq!(g.sectors[0].stock[0],5);assert_eq!(g.credits[0],75);g.sectors[0].stock[0]=30;g.automated_market();assert_eq!(g.sectors[0].stock[0],25);assert_eq!(g.credits[0],85);assert_eq!(g.commodity_prices[0],3);}
#[test] fn protects_cash_and_rejects_invalid_policy(){let mut g=Galaxy::new();assert!(command(&mut g,&["policy","24","ore","10","20"]).is_err());assert!(command(&mut g,&["policy","0","ore","20","10"]).is_err());command(&mut g,&["policy","0","parts","10","20"]).unwrap();g.sectors[0].stock[2]=0;g.credits[0]=60;g.automated_market();assert_eq!(g.credits[0],60);command(&mut g,&["policy","0","parts","off"]).unwrap();assert!(g.sectors[0].policies[2].is_none());}
}

#[cfg(test)] mod network_tests {use super::*;#[test] fn dispatches_surplus_and_preserves_reserve(){let mut g=Galaxy::new();g.build(1).unwrap();g.sectors[0].plants.clear();g.sectors[1].plants.clear();g.sectors[0].stock[1]=30;command(&mut g,&["policy","0","metal","10","25"]).unwrap();command(&mut g,&["policy","1","metal","10","20"]).unwrap();command(&mut g,&["network","0"]).unwrap();for _ in 0..8{g.step();}assert_eq!(g.sectors[0].stock[1],25);assert_eq!(g.sectors[1].stock[1],5);assert_eq!(g.delivered,[0,5,0,0]);}}

#[cfg(test)] mod regional_quote_tests {use super::*;#[test] fn quotes_reflect_local_shortage_and_surplus(){let mut g=Galaxy::new();g.build(1).unwrap();g.sectors[0].policies[1]=Some((10,20));g.sectors[1].policies[1]=Some((10,20));g.sectors[1].stock[1]=30;assert_eq!(g.local_price(0,Good::Metal),8);assert_eq!(g.local_price(1,Good::Metal),4);assert_eq!(g.commodity_prices[1],6);}
#[test] fn regional_transactions_use_quote(){let mut g=Galaxy::new();g.sectors[0].policies[1]=Some((10,20));g.trade(0,Good::Metal,2,"buy").unwrap();assert_eq!(g.credits[0],84);assert_eq!(g.sectors[0].stock[1],2);assert_eq!(g.commodity_prices[1],7);}}


#[cfg(test)] mod merchant_tests {use super::*;#[test] fn merchant_selects_positive_spread(){let mut g=Galaxy::new();g.build(1).unwrap();g.sectors[0].stock[1]=30;g.sectors[0].policies[1]=Some((10,20));g.sectors[1].policies[1]=Some((10,20));command(&mut g,&["merchant","0"]).unwrap();g.dispatch_network();assert!(matches!(g.ships[0].order,Order::Haul(Good::Metal,0,1)));}
#[test] fn merchant_reassigns_after_each_delivery(){let mut g=Galaxy::new();g.credits[0]=200;g.build(1).unwrap();g.build(5).unwrap();for s in &mut g.sectors{s.plants.clear();}g.sectors[0].stock[1]=60;for p in ["0","1","5"]{command(&mut g,&["policy",p,"metal","10","20"]).unwrap();}command(&mut g,&["merchant","0"]).unwrap();for _ in 0..40{g.step();}assert_eq!([0,1,5].map(|p|g.sectors[p].stock[1]),[20,20,20]);assert_eq!(g.delivered,[0,40,0,0]);assert!(matches!(g.ships[0].order,Order::Idle));}
#[test] fn merchant_requires_own_freighter(){let mut g=Galaxy::new();assert!(command(&mut g,&["merchant","1"]).is_err());assert!(command(&mut g,&["merchant","9"]).is_err());g.buy_class(0,Class::Fighter).unwrap();assert!(command(&mut g,&["merchant","2"]).is_err());}
#[test] fn version_1_replay_keeps_old_routing(){let mut g=Galaxy::new();g.legacy=true;g.credits[0]=200;g.build(1).unwrap();g.build(5).unwrap();for s in &mut g.sectors{s.plants.clear();}g.sectors[0].stock[1]=60;for p in ["0","1","5"]{command(&mut g,&["policy",p,"metal","10","20"]).unwrap();}command(&mut g,&["merchant","0"]).unwrap();for _ in 0..40{g.step();}assert_eq!(g.delivered,[0,60,0,0]);}}
