import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '@/styles/globals.css'
import { NotchApp } from './NotchApp'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <NotchApp />
  </StrictMode>,
)
