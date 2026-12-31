  // Added by Mathelier; see build.rs.

  // The places where the conditions of a piecewise function can change.
  // Returns false if they can't be found, for example with parameters.
  static bool condition_zeros(const gen & cond,const identificateur & x,vecteur & zeros,GIAC_CONTEXT){
    if (is_zero(derive(cond,x,contextptr)) && lidnt(cond).empty())
      return true; // 0 or 1
    if (cond.type!=_SYMB)
      return false;
    const unary_function_ptr & u=cond._SYMBptr->sommet;
    const gen & f=cond._SYMBptr->feuille;
    if (u==at_not)
      return condition_zeros(f,x,zeros,contextptr);
    if (f.type!=_VECT)
      return false;
    if (u==at_and || u==at_ou){
      const_iterateur it=f._VECTptr->begin(),itend=f._VECTptr->end();
      for (;it!=itend;++it){
	if (!condition_zeros(*it,x,zeros,contextptr))
	  return false;
      }
      return true;
    }
    if (f._VECTptr->size()!=2)
      return false;
    if (u!=at_inferieur_strict && u!=at_inferieur_egal && u!=at_superieur_strict && u!=at_superieur_egal && u!=at_equal && u!=at_equal2 && u!=at_same && u!=at_different)
      return false;
    gen d=f._VECTptr->front()-f._VECTptr->back();
    vecteur ids(lidnt(evalf(d,1,contextptr)));
    if (ids.empty())
      return true;
    if (ids.size()!=1 || ids.front()!=x)
      return false;
    vecteur vars(lvarx(d,x));
    if (vars.size()!=1 || vars.front()!=x)
      return false;
    vecteur sol=solve(d,x,0,contextptr);
    for (unsigned k=0;k<sol.size();++k){
      gen r=evalf_double(sol[k],1,contextptr);
      if (is_undef(sol[k]) || r.type!=_DOUBLE_)
	return false;
      zeros.push_back(sol[k]);
    }
    return true;
  }

  // Whether a condition holds at t: 1, 0, or -2 if it is unclear. Giac itself
  // leaves equations as they are.
  static int holds_at(const gen & cond,const identificateur & x,const gen & t,GIAC_CONTEXT){
    if (cond.type==_SYMB){
      const unary_function_ptr & u=cond._SYMBptr->sommet;
      const gen & f=cond._SYMBptr->feuille;
      if (u==at_not){
	int c=holds_at(f,x,t,contextptr);
	return c==-2?c:1-c;
      }
      if (f.type==_VECT && (u==at_and || u==at_ou)){
	int res=u==at_and?1:0;
	const_iterateur it=f._VECTptr->begin(),itend=f._VECTptr->end();
	for (;it!=itend;++it){
	  int c=holds_at(*it,x,t,contextptr);
	  if (c==-2)
	    return c;
	  if (c!=(u==at_and?1:0))
	    res=c;
	}
	return res;
      }
      if (f.type==_VECT && f._VECTptr->size()==2 && (u==at_equal || u==at_equal2 || u==at_same || u==at_different)){
	gen d=simplify(eval(subst(f._VECTptr->front()-f._VECTptr->back(),x,t,false,contextptr),1,contextptr),contextptr);
	if (!lidnt(evalf(d,1,contextptr)).empty())
	  return -2;
	return is_zero(d,contextptr)==(u!=at_different)?1:0;
      }
    }
    gen c=eval(subst(cond,x,t,false,contextptr),1,contextptr);
    return is_one(c)?1:(is_zero(c)?0:-2);
  }

  // The case that holds at t: its index, -1 for none, or -2 if it is unclear.
  static int case_at(const vecteur & v,const identificateur & x,const gen & t,GIAC_CONTEXT){
    int s=int(v.size());
    for (int j=0;j+1<s;j+=2){
      int c=holds_at(v[j],x,t,contextptr);
      if (c==1)
	return j+1;
      if (c==-2)
	return c;
    }
    return s%2?s-1:-1;
  }

  // Sorted places z where the case changes, the cases between them, and the
  // cases at them.
  static bool case_intervals(const vecteur & v_,const identificateur & x_,vecteur & z,vector<int> & between,vector<int> & at,GIAC_CONTEXT){
    // Something may be assumed about x, such as the limits of an integral.
    // Then places outside wouldn't be found.
    const identificateur x("piecewise_x");
    vecteur v(v_),zeros;
    for (unsigned j=0;j+1<v.size();j+=2)
      v[j]=quotesubst(v[j],x_,x,contextptr);
    for (unsigned j=0;j+1<v.size();j+=2){
      if (!condition_zeros(v[j],x,zeros,contextptr))
	return false;
    }
    vecteur all; vector<double> d;
    for (unsigned k=0;k<zeros.size();++k){
      double r=evalf_double(zeros[k],1,contextptr)._DOUBLE_val;
      unsigned pos=0;
      while (pos<d.size() && d[pos]<r)
	++pos;
      bool known=false;
      for (int n=int(pos)-1;n<=int(pos);++n){
	if (n>=0 && n<int(d.size()) && std::abs(d[n]-r)<=1e-10*(1+std::abs(r)))
	  known=true;
      }
      if (known)
	continue;
      all.insert(all.begin()+pos,zeros[k]);
      d.insert(d.begin()+pos,r);
    }
    int m=int(all.size());
    for (int k=0;k<=m;++k){
      gen t=0;
      if (m)
	t=k==0?all[0]-1:(k==m?all[m-1]+1:(all[k-1]+all[k])/2);
      int c=case_at(v,x,t,contextptr);
      int p=k?case_at(v,x,all[k-1],contextptr):-1;
      if (c==-2 || p==-2)
	return false;
      if (k && c==between.back() && p==c)
	continue; // nothing changes here
      between.push_back(c);
      if (k){
	z.push_back(all[k-1]);
	at.push_back(p);
      }
    }
    return true;
  }

  static bool is_a_number(const gen & g,GIAC_CONTEXT){
    return !is_undef(g) && !is_inf(g) && lop(g,at_limit).empty() && lop(g,at_bounded_function).empty();
  }

  static gen quiet_limit(const gen & g,const identificateur & x,const gen & a,int direction,GIAC_CONTEXT){
    try {
      return limit(g,x,a,direction,contextptr);
    } catch (std::runtime_error &){
      return undef;
    }
  }

  static gen quiet_value(const gen & g,const identificateur & x,const gen & a,GIAC_CONTEXT){
    try {
      return simplify(eval(subst(g,x,a,false,contextptr),1,contextptr),contextptr);
    } catch (std::runtime_error &){
      return undef;
    }
  }

  static bool same_value(const gen & a,const gen & b,GIAC_CONTEXT){
    if (!is_a_number(a,contextptr) || !is_a_number(b,contextptr))
      return false;
    gen d=simplify(a-b,contextptr);
    if (is_zero(d,contextptr))
      return true;
    d=evalf_double(d,1,contextptr);
    return d.type==_DOUBLE_ && std::abs(d._DOUBLE_val)<1e-12;
  }

  // Cases from left to right. At z[k], where between[k] and between[k+1] meet,
  // side[k] tells which of the two holds there: -1 for the left one, 1 for the
  // right one, 0 for neither, or 2 if both are the same. For 0 there is a value
  // in at[k], or nothing if that is undef. Giac turns a whole expression into
  // undef if there is one inside, so nothing is written where a function isn't
  // defined.
  static gen cases(const identificateur & x,const vecteur & z,const vecteur & between,const vecteur & at,const vector<int> & side,GIAC_CONTEXT){
    vecteur res;
    int m=int(z.size()),last=-1;
    bool gap=false; // some place before has no value
    for (int k=0;k<=m;++k){
      if (k<m && side[k]==2)
	continue;
      gen cond;
      bool conditions=false;
      if (gap && last>=0){
	cond=symbolic(side[last]==1?at_superieur_egal:at_superieur_strict,makesequence(x,z[last]));
	conditions=true;
      }
      if (k<m){
	gen end=symbolic(side[k]==-1?at_inferieur_egal:at_inferieur_strict,makesequence(x,z[k]));
	cond=conditions?symb_and(cond,end):end;
	conditions=true;
      }
      if (is_undef(between[k]))
	gap=true;
      else {
	if (conditions)
	  res.push_back(cond);
	else if (res.empty())
	  return between[k];
	res.push_back(between[k]);
      }
      if (k<m && side[k]==0){
	if (is_undef(at[k]))
	  gap=true;
	else {
	  res.push_back(symb_equal(x,z[k]));
	  res.push_back(at[k]);
	}
      }
      last=k;
    }
    return res.empty()?gen(undef):symbolic(at_piecewise,gen(res,_SEQ__VECT));
  }

  // The same cases with only x<a as conditions, leaving out what happens at
  // single points. That is enough for integrals.
  bool plain_cases(const vecteur & v,const identificateur & x,vecteur & res,GIAC_CONTEXT){
    vecteur z; vector<int> between,at;
    if (!case_intervals(v,x,z,between,at,contextptr))
      return false;
    res.clear();
    for (unsigned k=0;k<between.size();++k){
      if (k<z.size())
	res.push_back(symbolic(at_inferieur_strict,makesequence(x,z[k])));
      res.push_back(between[k]<0?gen(undef):v[between[k]]);
    }
    return true;
  }

  static bool derive_piecewise(const vecteur & v,const identificateur & x,gen & res,GIAC_CONTEXT){
    vecteur z; vector<int> between,at;
    if (!case_intervals(v,x,z,between,at,contextptr) || z.empty())
      return false;
    int m=int(z.size());
    vecteur slopes,points(m,undef);
    for (int k=0;k<=m;++k)
      slopes.push_back(between[k]<0 || is_undef(v[between[k]])?undef:derive(v[between[k]],x,contextptr));
    vector<int> side(m,0);
    for (int k=0;k<m;++k){
      if (at[k]<0 || is_undef(slopes[k]) || is_undef(slopes[k+1]))
	continue;
      gen value=quiet_value(v[at[k]],x,z[k],contextptr);
      if (!is_a_number(value,contextptr))
	continue;
      // From both sides, by definition of the derivative.
      gen left=quiet_limit((v[between[k]]-value)/(x-z[k]),x,z[k],-1,contextptr);
      gen right=quiet_limit((v[between[k+1]]-value)/(x-z[k]),x,z[k],1,contextptr);
      if (!same_value(left,right,contextptr))
	continue;
      points[k]=simplify(right,contextptr);
      if (same_value(quiet_value(slopes[k+1],x,z[k],contextptr),right,contextptr))
	side[k]=slopes[k]==slopes[k+1]?2:1;
      else if (same_value(quiet_value(slopes[k],x,z[k],contextptr),right,contextptr))
	side[k]=-1;
    }
    res=cases(x,z,slopes,points,side,contextptr);
    return true;
  }

  // Adds constants to the antiderivatives in v so that they meet.
  bool join_piecewise(const vecteur & v,const identificateur & x,gen & res,GIAC_CONTEXT){
    vecteur z; vector<int> between,at;
    if (!case_intervals(v,x,z,between,at,contextptr) || z.empty())
      return false;
    int m=int(z.size());
    vecteur parts;
    vector<int> side(m,1);
    gen constant=0;
    for (int k=0;k<=m;++k){
      if (between[k]<0 || is_undef(v[between[k]])){
	parts.push_back(undef);
	constant=0;
	continue;
      }
      const gen & part=v[between[k]];
      if (k){
	gen before=is_undef(parts[k-1])?undef:quiet_limit(parts[k-1],x,z[k-1],-1,contextptr);
	gen after=quiet_limit(part,x,z[k-1],1,contextptr);
	constant=is_a_number(before,contextptr) && is_a_number(after,contextptr)?simplify(before-after,contextptr):gen(0);
      }
      parts.push_back(is_zero(constant)?part:part+constant);
      if (k && parts[k]==parts[k-1])
	side[k-1]=2;
    }
    res=cases(x,z,parts,vecteur(m,undef),side,contextptr);
    return true;
  }

  // Leaves out the cases that only hold at one point.
  gen without_points(const gen & e,GIAC_CONTEXT){
    vecteur old(lop(e,at_piecewise)),pieces;
    if (old.empty())
      return e;
    for (unsigned k=0;k<old.size();++k){
      const gen & f=old[k]._SYMBptr->feuille;
      if (f.type!=_VECT){
	pieces.push_back(old[k]);
	continue;
      }
      const vecteur & v=*f._VECTptr;
      vecteur kept;
      int s=int(v.size());
      for (int j=0;j+1<s;j+=2){
	if (v[j].is_symb_of_sommet(at_equal) || v[j].is_symb_of_sommet(at_equal2) || v[j].is_symb_of_sommet(at_same))
	  continue;
	kept.push_back(v[j]);
	kept.push_back(v[j+1]);
      }
      if (s%2)
	kept.push_back(v[s-1]);
      if (kept.empty())
	pieces.push_back(undef);
      else
	pieces.push_back(kept.size()==1?kept.front():symbolic(at_piecewise,gen(kept,_SEQ__VECT)));
    }
    return subst(e,old,pieces,false,contextptr);
  }

