import { useEffect, useState } from 'react'
import type { FormEvent } from 'react'
import { BrowserRouter, NavLink, Navigate, Route, Routes, useNavigate } from 'react-router-dom'
import { BarChart3, LayoutGrid, LogOut, Map, Menu, Plus, Settings, Users, X } from 'lucide-react'
import { api } from './services/api'
import './App.css'

type User = { id:string;name:string;email:string;role:'ADMIN'|'USER';assigned_seat_id?:string }
type Room = { id:string;name:string;description?:string;tables:number;seats:number;tasks:number;completed_tasks:number;pending_tasks:number }
type Table = { id:string;room_id:string;name:string }
type Seat = { id:string;table_id:string;name:string }
type Task = { id:string;room_id:string;title:string;description?:string;status:'todo'|'in_progress'|'done';assignment_type:'table'|'seat';assigned_table_id?:string;assigned_seat_id?:string }
type Subtask = { id:string;task_id:string;title:string;description?:string;status:'todo'|'done' }

function App(){
  const [user,setUser]=useState<User|null>(null)
  const [loading,setLoading]=useState(true)
  useEffect(()=>{api.get('/auth/me').then(r=>setUser(r.data)).catch(()=>setUser(null)).finally(()=>setLoading(false))},[])
  if(loading)return <div className="loading">Loading...</div>
  return <BrowserRouter>{user?<Authenticated user={user} setUser={setUser}/>:<Login setUser={setUser}/>}</BrowserRouter>
}

function Login({setUser}:{setUser:(u:User)=>void}){
  const [email,setEmail]=useState('admin@classroom.test')
  const [password,setPassword]=useState('Admin123!')
  const [error,setError]=useState('')
  const submit=async(e:FormEvent)=>{e.preventDefault();setError('');try{const r=await api.post('/auth/login',{email,password});setUser(r.data.user)}catch(e:any){setError(e.response?.data?.error||'Login failed')}}
  return <main className="login-page">
    <section className="login-card">
      <div className="brand"><span className="brand-mark">CM</span><div><strong>Classroom</strong><small>Management</small></div></div>
      <h1>Welcome back</h1><p>Sign in to manage your classroom.</p>
      <form onSubmit={submit}>
        <label>Email<input type="email" value={email} onChange={e=>setEmail(e.target.value)} required/></label>
        <label>Password<input type="password" value={password} onChange={e=>setPassword(e.target.value)} required/></label>
        {error&&<div className="error">{error}</div>}
        <button className="primary" type="submit">Sign in</button>
      </form>
      <div className="demo-note">Development demo: admin@classroom.test / Admin123!</div>
    </section>
  </main>
}

function Authenticated({user,setUser}:{user:User,setUser:(u:User|null)=>void}){
  const [open,setOpen]=useState(false)
  const navigate=useNavigate()
  const logout=async()=>{await api.post('/auth/logout');setUser(null);navigate('/')}
  const nav=[
    {to:'/dashboard',label:'Dashboard',icon:BarChart3},
    {to:'/rooms',label:'Rooms',icon:Settings,admin:true},
    {to:'/kanban',label:'Kanban',icon:LayoutGrid},
    {to:'/floor-plan',label:'Floor Plan',icon:Map},
  ]
  return <div className="app-shell">
    <aside className={open?'sidebar open':'sidebar'}>
      <div className="sidebar-brand"><span className="brand-mark">CM</span><strong>Classroom</strong><button className="close" onClick={()=>setOpen(false)}><X/></button></div>
      <nav>{nav.filter(n=>!n.admin||user.role==='ADMIN').map(n=>{const Icon=n.icon;return <NavLink key={n.to} to={n.to} onClick={()=>setOpen(false)}><Icon/><span>{n.label}</span></NavLink>})}</nav>
      <div className="profile"><div className="avatar">{user.name[0]}</div><div><strong>{user.name}</strong><small>{user.role==='ADMIN'?'Administrator':'Student'}</small></div><button onClick={logout} title="Logout"><LogOut/></button></div>
    </aside>
    {open&&<button className="overlay" onClick={()=>setOpen(false)} aria-label="Close menu"/>}
    <div className="main"><header><button className="menu" onClick={()=>setOpen(true)}><Menu/></button><div><strong>Classroom Manager</strong><small>{user.role==='ADMIN'?'Administration':'Student workspace'}</small></div></header>
      <main className="content"><Routes>
        <Route path="/" element={<Navigate to="/dashboard"/>}/>
        <Route path="/dashboard" element={user.role==='ADMIN'?<AdminDashboard/>:<UserDashboard/>}/>
        {user.role==='ADMIN'&&<Route path="/rooms" element={<Rooms/>}/>}
        <Route path="/kanban" element={<Kanban user={user}/>}/>
        <Route path="/floor-plan" element={<FloorPlan/>}/>
      </Routes></main>
    </div>
  </div>
}

function Stat({label,value,color}:{label:string,value:number|string,color:string}){return <div className="stat-card"><div className="stat-icon" style={{background:color}}><BarChart3/></div><div><small>{label}</small><strong>{value}</strong></div></div>}

function AdminDashboard(){
  const [data,setData]=useState<any>(null)
  useEffect(()=>{api.get('/dashboard/admin').then(r=>setData(r.data))},[])
  if(!data)return <div className="loading">Loading dashboard...</div>
  return <div><PageTitle title="Dashboard" subtitle="Real-time classroom overview"/><div className="stats-grid">
    <Stat label="Rooms" value={data.total_rooms} color="#2563eb"/><Stat label="Tables" value={data.total_tables} color="#7c3aed"/><Stat label="Seats" value={data.total_seats} color="#0891b2"/>
    <Stat label="Users" value={data.total_users} color="#db2777"/><Stat label="Tasks" value={data.total_tasks} color="#64748b"/><Stat label="To do" value={data.todo_tasks} color="#94a3b8"/>
    <Stat label="In progress" value={data.in_progress_tasks} color="#2563eb"/><Stat label="Completed" value={data.completed_tasks} color="#16a34a"/>
  </div></div>
}

function UserDashboard(){
  const [data,setData]=useState<any>(null)
  useEffect(()=>{api.get('/dashboard/user').then(r=>setData(r.data))},[])
  if(!data)return <div className="loading">Loading dashboard...</div>
  return <div><PageTitle title="My Dashboard" subtitle="Your seat, table, and assignments"/>
    <div className="assignment-grid"><div className="panel"><small>Assigned room</small><h3>{data.assigned_room?.name||'Not assigned'}</h3></div><div className="panel"><small>Assigned table</small><h3>{data.assigned_table?.name||'Not assigned'}</h3></div><div className="panel"><small>Assigned seat</small><h3>{data.assigned_seat?.name||'Not assigned'}</h3></div></div>
    <div className="panel progress-panel"><div><small>Overall progress</small><strong>{data.progress}%</strong></div><div className="progress"><span style={{width:`${data.progress}%`}}/></div><div className="counts"><span>{data.pending_tasks} pending</span><span>{data.completed_tasks} completed</span></div></div>
    <div className="task-section"><h2>Individual tasks</h2>{data.individual_tasks.map((t:Task)=><TaskRow key={t.id} task={t}/>)||<Empty/>}</div>
  </div>
}

function PageTitle({title,subtitle}:{title:string,subtitle:string}){return <div className="page-title"><div><h1>{title}</h1><p>{subtitle}</p></div></div>}

function Rooms(){
  const [rooms,setRooms]=useState<Room[]>([])
  const [selected,setSelected]=useState<Room|null>(null)
  const [tables,setTables]=useState<Table[]>([])
  const [roomName,setRoomName]=useState('')
  const [error,setError]=useState('')
  const load=()=>api.get('/rooms').then(r=>setRooms(r.data))
  useEffect(()=>{load()},[])
  useEffect(()=>{if(selected)api.get(`/rooms/${selected.id}/tables`).then(r=>setTables(r.data))},[selected])
  const addRoom=async(e:FormEvent)=>{e.preventDefault();try{await api.post('/rooms',{name:roomName,description:''});setRoomName('');load()}catch(e:any){setError(e.response?.data?.error||'Could not add room')}}
  const removeRoom=async(id:string)=>{if(confirm('Delete this room and all its classroom data?')){await api.delete(`/rooms/${id}`);if(selected?.id===id)setSelected(null);load()}}
  return <div><PageTitle title="Rooms" subtitle="Manage classrooms, tables, and seats"/>
    <form className="inline-form" onSubmit={addRoom}><input value={roomName} onChange={e=>setRoomName(e.target.value)} placeholder="New room name" required/><button className="primary"><Plus/>Add room</button></form>{error&&<div className="error">{error}</div>}
    <div className="rooms-layout"><div className="room-list">{rooms.map(r=><button key={r.id} className={selected?.id===r.id?'room-row selected':'room-row'} onClick={()=>setSelected(r)}><div><strong>{r.name}</strong><small>{r.description||'No description'}</small></div><span>{r.tables} tables · {r.seats} seats</span><button className="icon-btn" onClick={e=>{e.stopPropagation();removeRoom(r.id)}}>×</button></button>)}</div>
    {selected&&<TableManager room={selected} tables={tables} setTables={setTables}/>}
    </div>
  </div>
}

function TableManager({room,tables,setTables}:{room:Room,tables:Table[],setTables:(t:Table[])=>void}){
  const [name,setName]=useState('')
  const [active,setActive]=useState<Table|null>(null)
  const [seats,setSeats]=useState<Seat[]>([])
  const [seatName,setSeatName]=useState('')
  useEffect(()=>{setActive(null);setSeats([])},[room.id])
  useEffect(()=>{if(active)api.get(`/tables/${active.id}/seats`).then(r=>setSeats(r.data))},[active])
  const addTable=async(e:FormEvent)=>{e.preventDefault();const r=await api.post(`/rooms/${room.id}/tables`,{name});setTables([...tables,r.data]);setName('')}
  const addSeat=async(e:FormEvent)=>{e.preventDefault();if(!active)return;const r=await api.post(`/tables/${active.id}/seats`,{name:seatName});setSeats([...seats,r.data]);setSeatName('')}
  return <div className="panel table-manager"><h2>{room.name}</h2><form className="inline-form" onSubmit={addTable}><input value={name} onChange={e=>setName(e.target.value)} placeholder="Table name" required/><button className="secondary"><Plus/>Table</button></form>
    <div className="table-seat-layout"><div>{tables.map(t=><button key={t.id} className={active?.id===t.id?'chip active':'chip'} onClick={()=>setActive(t)}>{t.name}</button>)}</div>{active&&<div><h3>{active.name} seats</h3><form className="inline-form" onSubmit={addSeat}><input value={seatName} onChange={e=>setSeatName(e.target.value)} placeholder="Seat name" required/><button className="secondary"><Plus/>Seat</button></form><div className="seat-list">{seats.map(s=><span key={s.id}>{s.name}</span>)}</div></div>}</div>
  </div>
}

function TaskRow({task}:{task:Task}){
  const [subtasks,setSubtasks]=useState<Subtask[]>([])
  useEffect(()=>{api.get(`/tasks/${task.id}/subtasks`).then(r=>setSubtasks(r.data)).catch(()=>{})},[task.id])
  const complete=async(s:Subtask)=>{await api.patch(`/subtasks/${s.id}/status`,{status:s.status==='done'?'todo':'done'});setSubtasks(v=>v.map(x=>x.id===s.id?{...x,status:s.status==='done'?'todo':'done'}:x))}
  const done=subtasks.filter(s=>s.status==='done').length
  const progress=subtasks.length?Math.round(done/subtasks.length*100):task.status==='done'?100:0
  return <div className="task-row"><div><strong>{task.title}</strong><small>{task.description||'No description'}</small></div><div className="progress-mini"><span style={{width:`${progress}%`}}/></div><b>{progress}%</b>{subtasks.map(s=><label className="subtask" key={s.id}><input type="checkbox" checked={s.status==='done'} onChange={()=>complete(s)}/>{s.title}</label>)}</div>
}

function Kanban({user}:{user:User}){
  const [tasks,setTasks]=useState<Task[]>([])
  const [rooms,setRooms]=useState<Room[]>([])
  const [show,setShow]=useState(false)
  const [form,setForm]=useState({room_id:'',title:'',description:'',assignment_type:'table',assigned_table_id:'',assigned_seat_id:''})
  const [tables,setTables]=useState<Table[]>([])
  const [seats,setSeats]=useState<Seat[]>([])
  const load=()=>api.get('/tasks').then(r=>setTasks(r.data))
  useEffect(()=>{load();api.get('/rooms').then(r=>setRooms(r.data))},[])
  useEffect(()=>{if(form.room_id)api.get(`/rooms/${form.room_id}/tables`).then(r=>setTables(r.data))},[form.room_id])
  useEffect(()=>{if(form.assigned_table_id)api.get(`/tables/${form.assigned_table_id}/seats`).then(r=>setSeats(r.data))},[form.assigned_table_id])
  const move=async(task:Task,status:Task['status'])=>{await api.patch(`/tasks/${task.id}/status`,{status});setTasks(v=>v.map(t=>t.id===task.id?{...t,status}:t))}
  const create=async(e:FormEvent)=>{e.preventDefault();await api.post('/tasks',{...form,status:'todo',assigned_table_id:form.assignment_type==='table'?form.assigned_table_id:null,assigned_seat_id:form.assignment_type==='seat'?form.assigned_seat_id:null});setShow(false);load()}
  const columns:{key:Task['status'];title:string}[]=[{key:'todo',title:'TO DO'},{key:'in_progress',title:'IN PROGRESS'},{key:'done',title:'DONE'}]
  return <div><div className="page-title"><div><h1>Kanban Board</h1><p>Track and update classroom work</p></div>{user.role==='ADMIN'&&<button className="primary" onClick={()=>setShow(true)}><Plus/>New task</button>}</div>
    {show&&<form className="task-form panel" onSubmit={create}><div className="form-head"><h2>Create task</h2><button type="button" onClick={()=>setShow(false)}><X/></button></div>
      <input value={form.title} onChange={e=>setForm({...form,title:e.target.value})} placeholder="Task title" required/>
      <textarea value={form.description} onChange={e=>setForm({...form,description:e.target.value})} placeholder="Description"/>
      <select value={form.room_id} onChange={e=>setForm({...form,room_id:e.target.value,assigned_table_id:'',assigned_seat_id:''})} required><option value="">Select room</option>{rooms.map(r=><option key={r.id} value={r.id}>{r.name}</option>)}</select>
      <select value={form.assignment_type} onChange={e=>setForm({...form,assignment_type:e.target.value})}><option value="table">Table task</option><option value="seat">Individual task</option></select>
      {form.assignment_type==='table'?<select value={form.assigned_table_id} onChange={e=>setForm({...form,assigned_table_id:e.target.value})} required><option value="">Select table</option>{tables.map(t=><option key={t.id} value={t.id}>{t.name}</option>)}</select>:<select value={form.assigned_seat_id} onChange={e=>setForm({...form,assigned_seat_id:e.target.value})} required><option value="">Select seat</option>{seats.map(s=><option key={s.id} value={s.id}>{s.name}</option>)}</select>}
      <button className="primary" type="submit">Create task</button>
    </form>}
    <div className="kanban">{columns.map(col=><section key={col.key} className="kanban-column"><div className="column-head"><span className={`status-dot ${col.key}`}/><h2>{col.title}</h2><b>{tasks.filter(t=>t.status===col.key).length}</b></div>
      {tasks.filter(t=>t.status===col.key).map(task=><TaskCard key={task.id} task={task} move={move}/>)}
      {tasks.filter(t=>t.status===col.key).length===0&&<div className="empty-column">No tasks</div>}
    </section>)}</div>
  </div>
}

function TaskCard({task,move}:{task:Task,move:(t:Task,s:Task['status'])=>void}){
  const [subtasks,setSubtasks]=useState<Subtask[]>([])
  useEffect(()=>{api.get(`/tasks/${task.id}/subtasks`).then(r=>setSubtasks(r.data)).catch(()=>{})},[task.id])
  const done=subtasks.filter(s=>s.status==='done').length
  const progress=subtasks.length?Math.round(done/subtasks.length*100):task.status==='done'?100:0
  return <article className="task-card"><div className="task-card-top"><span className={`status-badge ${task.status}`}>{task.status.replace('_',' ')}</span><b>{progress}%</b></div><h3>{task.title}</h3><p>{task.description||'No description'}</p><div className="assignment"><Users/><span>{task.assignment_type==='table'?'Table':'Seat'} assignment</span></div><div className="progress-mini"><span style={{width:`${progress}%`}}/></div><small>{done}/{subtasks.length} subtasks</small><div className="card-actions">{task.status==='todo'&&<button onClick={()=>move(task,'in_progress')}>Start</button>}{task.status==='in_progress'&&<><button onClick={()=>move(task,'todo')}>To do</button><button onClick={()=>move(task,'done')}>Complete</button></>}{task.status==='done'&&<button onClick={()=>move(task,'in_progress')}>Reopen</button>}</div></article>
}

function FloorPlan(){
  const [rooms,setRooms]=useState<Room[]>([])
  const [roomId,setRoomId]=useState('')
  const [plan,setPlan]=useState<any>(null)
  useEffect(()=>{api.get('/rooms').then(r=>{setRooms(r.data);if(r.data[0])setRoomId(r.data[0].id)})},[])
  useEffect(()=>{if(roomId)api.get(`/rooms/${roomId}/floor-plan`).then(r=>setPlan(r.data))},[roomId])
  return <div><PageTitle title="Floor Plan" subtitle="Visual classroom layout"/>
    <select className="room-select" value={roomId} onChange={e=>setRoomId(e.target.value)}>{rooms.map(r=><option key={r.id} value={r.id}>{r.name}</option>)}</select>
    {plan&&<div className="floor-grid">{plan.tables.map((t:any)=><section className="floor-table" key={t.id}><div className="floor-head"><strong>{t.name}</strong><span>{t.tasks.length+t.seats.reduce((n:any,s:any)=>n+s.task_count,0)} tasks</span></div><div className="table-indicator">{t.tasks.map((task:Task)=><span key={task.id} title={task.title} className={`status-dot ${task.status}`}/>)}</div><div className="seats-grid">{t.seats.map((s:any)=><div className="floor-seat" key={s.id}><b>{s.name}</b><div>{s.tasks.map((task:Task)=><span key={task.id} className={`status-dot ${task.status}`} title={task.title}/>)}</div></div>)}</div></section>)}</div>}
  </div>
}

function Empty(){return <div className="empty-column">No tasks assigned</div>}

export default App
